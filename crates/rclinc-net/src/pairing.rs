//! The pairing protocol `rclinc/pair/1`, the only one that strangers may use,
//! and only while the user has opened the pairing window.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use iroh::{
    Endpoint, RelayUrl,
    endpoint::{Connection, ConnectionError, RecvStream, SendStream},
    protocol::{AcceptError, ProtocolHandler},
};
use rand_core::OsRng;
use rclinc_core::{
    DeviceId, DeviceName, MAX_PAIRING_FRAME_BYTES, Newcomer, PAIR_ALPN, PairingCode, PairingError,
    PairingMessage, PairingWindow, PeerAddr,
    codec::{HEADER_BYTES, decode_payload, encode_frame, payload_length},
};
use thiserror::Error;
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

use crate::network::{NetEvent, endpoint_addr, is_other_device};

/// How long one pairing connection may take, from its first message on.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(10);

/// How long connecting to a single device may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to look for a device with an open window.
const SEARCH_TIME: Duration = Duration::from_secs(30);

/// How long the last message may take to arrive.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// Close codes of a pairing connection.
pub(crate) mod close_code {
    /// Paired.
    pub(super) const DONE: u32 = 0;
    /// No window is open, or somebody else is using it.
    pub(crate) const NOT_OPEN: u32 = 1;
    /// Pairing failed.
    pub(super) const FAILED: u32 = 2;
}

/// Why a device could not pair by entering a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum JoinError {
    /// The search found nobody who is waiting for a code.
    #[error(
        "found no device with an open pairing window on the local network; \
         run `rclinc pair start` there, or name the device with --peer"
    )]
    NobodyFound,
    /// The search is not possible.
    #[error("discovery on the local network is off; name the device with --peer")]
    NoDiscovery,
    /// The given device does not answer.
    #[error("cannot reach that device")]
    Unreachable,
    /// Somebody else is at the given address.
    #[error(
        "another device answered at that address; check id and address, and try again after a minute"
    )]
    WrongDevice,
    /// The given device does not accept a code at the moment.
    #[error("that device has no open pairing window; run `rclinc pair start` there")]
    NotOpen,
    /// The exchange failed. The code is void.
    #[error("{0}; get a new code with `rclinc pair start`")]
    Failed(#[from] PairingError),
}

/// Devices that currently announce themselves on the local network.
pub(crate) type Nearby = watch::Receiver<BTreeSet<DeviceId>>;

/// The sponsor's side: the window and the newcomers waiting for admission.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sponsor(Arc<Mutex<SponsorState>>);

#[derive(Debug, Default)]
struct SponsorState {
    window: PairingWindow,
    admissions: BTreeMap<DeviceId, oneshot::Sender<bool>>,
}

impl Sponsor {
    fn state(&self) -> MutexGuard<'_, SponsorState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn open(&self) -> PairingCode {
        let code = PairingCode::generate(&mut OsRng);
        self.state().window.open(code.clone(), Instant::now());
        code
    }

    pub(crate) fn close(&self) {
        self.state().window.close();
    }

    pub(crate) fn is_active(&self) -> bool {
        self.state().window.is_active(Instant::now())
    }

    pub(crate) fn is_available(&self) -> bool {
        self.state().window.is_available(Instant::now())
    }

    /// Tells a newcomer that proved itself whether it is a member now.
    pub(crate) fn admit(&self, device: DeviceId, admitted: bool) {
        if let Some(waiting) = self.state().admissions.remove(&device) {
            let _ = waiting.send(admitted);
        }
    }
}

/// Accepts pairing connections.
#[derive(Debug)]
pub(crate) struct PairingHandler {
    pub(crate) local: DeviceId,
    pub(crate) sponsor: Sponsor,
    pub(crate) events: mpsc::Sender<NetEvent>,
}

impl ProtocolHandler for PairingHandler {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let peer = DeviceId::from_bytes(*connection.remote_id().as_bytes());
        // The handshake hook has checked the window already, but only now is
        // it reserved for this connection.
        let claimed = self.sponsor.state().window.claim(peer, Instant::now());
        if claimed.is_err() {
            connection.close(close_code::NOT_OPEN.into(), b"no pairing window");
            return Ok(());
        }
        let mut code_used = false;
        let exchange = self.exchange(peer, &connection, &mut code_used);
        let result = timeout(EXCHANGE_TIMEOUT, exchange)
            .await
            .unwrap_or(Err(PairingError::Interrupted));
        self.sponsor.state().window.release(peer);
        match result {
            Ok(()) => {
                // Let the newcomer read the welcome and close first.
                let _ = timeout(GOODBYE_TIMEOUT, connection.closed()).await;
                connection.close(close_code::DONE.into(), b"");
            }
            Err(error) => {
                connection.close(close_code::FAILED.into(), b"pairing failed");
                if code_used {
                    let event = NetEvent::PairingFailed(peer, error);
                    let _ = self.events.send(event).await;
                }
            }
        }
        Ok(())
    }
}

impl PairingHandler {
    async fn exchange(
        &self,
        peer: DeviceId,
        connection: &Connection,
        code_used: &mut bool,
    ) -> Result<(), PairingError> {
        let streams = connection.accept_bi().await;
        let (mut send, mut receive) = streams.map_err(|_| PairingError::Interrupted)?;
        let PairingMessage::Start { pake } = read(&mut receive).await? else {
            return Err(PairingError::Malformed);
        };
        *code_used = true;
        let (pake, confirmation) = self.sponsor.state().window.answer(
            self.local,
            peer,
            pake,
            Instant::now(),
            &mut OsRng,
        )?;
        write(&mut send, &PairingMessage::Reply { pake, confirmation }).await?;

        let (confirmation, name) = match read(&mut receive).await {
            Ok(PairingMessage::Confirm { confirmation, name }) => (confirmation, name),
            Ok(_) => return Err(PairingError::Malformed),
            // The newcomer closes with this code if our proof does not fit.
            Err(_) if closed_with(connection) == Some(close_code::FAILED) => {
                return Err(PairingError::WrongCode);
            }
            Err(error) => return Err(error),
        };
        let admission = {
            let mut state = self.sponsor.state();
            state.window.confirm(peer, &confirmation, Instant::now())?;
            let (sender, admission) = oneshot::channel();
            state.admissions.insert(peer, sender);
            admission
        };
        // The newcomer must be a member before it hears from us, because it
        // connects for the member list right away.
        let paired = NetEvent::Paired { device: peer, name };
        let _ = self.events.send(paired).await;
        if admission.await != Ok(true) {
            return Err(PairingError::Refused);
        }
        write(&mut send, &PairingMessage::Welcome).await?;
        let _ = send.finish();
        Ok(())
    }
}

/// The application close code sent by the other side, if it closed.
fn closed_with(connection: &Connection) -> Option<u32> {
    match connection.close_reason()? {
        ConnectionError::ApplicationClosed(close) => {
            u32::try_from(close.error_code.into_inner()).ok()
        }
        _ => None,
    }
}

async fn write(stream: &mut SendStream, message: &PairingMessage) -> Result<(), PairingError> {
    let frame =
        encode_frame(message, MAX_PAIRING_FRAME_BYTES).map_err(|_| PairingError::Malformed)?;
    let written = stream.write_all(&frame).await;
    written.map_err(|_| PairingError::Interrupted)
}

async fn read(stream: &mut RecvStream) -> Result<PairingMessage, PairingError> {
    let mut header = [0; HEADER_BYTES];
    let received = stream.read_exact(&mut header).await;
    received.map_err(|_| PairingError::Interrupted)?;
    let length =
        payload_length(header, MAX_PAIRING_FRAME_BYTES).map_err(|_| PairingError::Malformed)?;
    let mut payload = vec![0; length];
    let received = stream.read_exact(&mut payload).await;
    received.map_err(|_| PairingError::Interrupted)?;
    decode_payload(&payload).map_err(|_| PairingError::Malformed)
}

/// The newcomer's side: enters codes at other devices.
#[derive(Debug, Clone)]
pub(crate) struct Joiner {
    pub(crate) endpoint: Endpoint,
    pub(crate) relays: Vec<RelayUrl>,
    pub(crate) local: DeviceId,
    pub(crate) name: DeviceName,
    pub(crate) code: PairingCode,
}

impl Joiner {
    /// Enters the code at one device.
    pub(crate) async fn join(&self, sponsor: PeerAddr) -> Result<(), JoinError> {
        let remote = endpoint_addr(&sponsor, &self.relays).ok_or(JoinError::Unreachable)?;
        let sponsor = sponsor.device;
        let connect = self.endpoint.connect(remote, PAIR_ALPN);
        let connection = timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(|_| JoinError::Unreachable)?
            .map_err(|error| {
                tracing::debug!(peer = %sponsor.short(), %error, "cannot connect for pairing");
                if is_other_device(&error) {
                    JoinError::WrongDevice
                } else {
                    JoinError::Unreachable
                }
            })?;
        let result = timeout(EXCHANGE_TIMEOUT, self.exchange(sponsor, &connection))
            .await
            .unwrap_or(Err(JoinError::Failed(PairingError::Interrupted)));
        let code = match result {
            Ok(()) => close_code::DONE,
            Err(_) => close_code::FAILED,
        };
        connection.close(code.into(), b"");
        result
    }

    async fn exchange(&self, sponsor: DeviceId, connection: &Connection) -> Result<(), JoinError> {
        // Until the sponsor has answered, nothing has happened that could have
        // cost the code.
        let not_started = |_| match closed_with(connection) {
            Some(close_code::NOT_OPEN) => JoinError::NotOpen,
            _ => JoinError::Unreachable,
        };
        let streams = connection.open_bi().await;
        let (mut send, mut receive) =
            streams.map_err(|_| not_started(PairingError::Interrupted))?;
        let (newcomer, pake) = Newcomer::start(&self.code, self.local, sponsor, &mut OsRng);
        write(&mut send, &PairingMessage::Start { pake })
            .await
            .map_err(not_started)?;
        let reply = read(&mut receive).await;
        let (pake, confirmation) = match reply {
            Ok(PairingMessage::Reply { pake, confirmation }) => (pake, confirmation),
            Err(error @ PairingError::Interrupted) => return Err(not_started(error)),
            _ => return Err(PairingError::Malformed.into()),
        };
        let confirmation = newcomer.verify(pake, &confirmation)?;
        let name = self.name.clone();
        write(&mut send, &PairingMessage::Confirm { confirmation, name }).await?;
        match read(&mut receive).await {
            Ok(PairingMessage::Welcome) => Ok(()),
            Ok(_) => Err(PairingError::Malformed.into()),
            Err(_) if closed_with(connection) == Some(close_code::FAILED) => {
                Err(PairingError::Refused.into())
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Enters the code at every nearby device until one accepts it.
    pub(crate) async fn search(&self, nearby: Nearby) -> Result<DeviceId, JoinError> {
        timeout(SEARCH_TIME, self.try_all(nearby))
            .await
            .unwrap_or(Err(JoinError::NobodyFound))
    }

    async fn try_all(&self, mut nearby: Nearby) -> Result<DeviceId, JoinError> {
        let mut tried = BTreeSet::new();
        loop {
            let next = nearby
                .borrow_and_update()
                .iter()
                .find(|device| !tried.contains(*device))
                .copied();
            let Some(device) = next else {
                if nearby.changed().await.is_err() {
                    return Err(JoinError::NobodyFound);
                }
                continue;
            };
            tried.insert(device);
            match self.join(device.into()).await {
                Ok(()) => return Ok(device),
                // Never go on after a wrong code: a crowd of fake devices would
                // get one guess each.
                Err(error @ JoinError::Failed(_)) => return Err(error),
                Err(error) => {
                    tracing::debug!(peer = %device.short(), %error, "not the one to pair with");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rclinc_core::DeviceKey;

    use super::*;
    use crate::{MemoryLookup, NetConfig, Network, generate_key};

    type Events = mpsc::Receiver<NetEvent>;

    async fn sponsor(lookup: &MemoryLookup) -> (DeviceId, Network, Events) {
        let key = generate_key();
        let config = NetConfig::loopback(lookup.clone());
        let (network, events) = Network::start(&key, &config).await.unwrap();
        lookup.set_endpoint_info(network.local_addr());
        (key.id(), network, events)
    }

    async fn joiner(lookup: &MemoryLookup, code: PairingCode) -> Joiner {
        let key = DeviceKey::from_bytes(&[9; 32]);
        let config = NetConfig::loopback(lookup.clone());
        Joiner {
            relays: Vec::new(),
            endpoint: config.endpoint(&key).unwrap().bind().await.unwrap(),
            local: key.id(),
            name: DeviceName::new("newcomer").unwrap(),
            code,
        }
    }

    #[tokio::test]
    async fn the_search_skips_devices_without_a_window() {
        let lookup = MemoryLookup::new();
        let mut sponsors = [sponsor(&lookup).await, sponsor(&lookup).await];
        // The search goes by id, so it asks the device without a window first.
        sponsors.sort_by_key(|(id, ..)| *id);
        let [(closed, ..), (open, network, events)] = &mut sponsors;
        let joiner = joiner(&lookup, network.open_pairing()).await;

        // Both show up only while the search is running.
        let (sender, nearby) = watch::channel(BTreeSet::new());
        let appear = async {
            sender.send_modify(|nearby| nearby.extend([*closed, *open]));
            match events.recv().await {
                Some(NetEvent::Paired { device, .. }) => network.admit(device, true),
                other => panic!("{other:?}"),
            }
        };
        let both = async { tokio::join!(joiner.search(nearby), appear) };
        let (found, ()) = timeout(Duration::from_secs(20), both).await.unwrap();
        assert_eq!(found, Ok(*open));
    }

    #[tokio::test]
    async fn the_search_ends_with_the_first_wrong_guess() {
        let lookup = MemoryLookup::new();
        let (first, first_network, mut first_events) = sponsor(&lookup).await;
        let (second, second_network, mut second_events) = sponsor(&lookup).await;
        let taken = [first_network.open_pairing(), second_network.open_pairing()];
        let mut codes = (0..3).map(|number| PairingCode::try_from(number).unwrap());
        let wrong = codes.find(|code| !taken.contains(code)).unwrap();
        let joiner = joiner(&lookup, wrong).await;
        let (_sender, nearby) = watch::channel(BTreeSet::from([first, second]));
        assert_eq!(
            joiner.search(nearby).await,
            Err(JoinError::Failed(PairingError::WrongCode))
        );
        // The sponsor that was asked notices; the other one was left alone.
        let event = tokio::select! {
            event = first_events.recv() => event,
            event = second_events.recv() => event,
        };
        let failed = NetEvent::PairingFailed(joiner.local, PairingError::WrongCode);
        assert_eq!(event, Some(failed));
        let windows = [&first_network, &second_network].map(|network| network.is_pairing());
        assert_eq!(windows.into_iter().filter(|open| *open).count(), 1);
    }
}
