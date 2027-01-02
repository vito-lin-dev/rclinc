//! The pairing protocol `rclinc/pair/1`, the only one that strangers may use,
//! and only while the user has opened the pairing window.

use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use iroh::{
    Endpoint, EndpointAddr, RelayUrl,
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
    task::JoinSet,
    time::{sleep, sleep_until, timeout},
};

use crate::network::{NetEvent, endpoint_addr, handshake_error, is_other_device};

/// How long one pairing connection may take, from its first message on.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(10);

/// How long connecting to a single device may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to look for a device with an open window.
const SEARCH_TIME: Duration = Duration::from_secs(30);

/// How long the search leaves a device alone that could not be reached or had no open
/// window. People often enter the code before the window is open.
const RETRY_PAUSE: Duration = Duration::from_secs(3);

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
    /// The search found no other device at all.
    #[error(
        "found no other device on the local network. Devices on different networks cannot \
         see each other: run `rclinc id` on the member, then try again with `--peer <ID>`"
    )]
    NobodyFound,
    /// The search found devices, but could not connect to any.
    #[error(
        "found {found} other device{} on the local network, but could not connect to {}. A \
         firewall may be in the way; see \"Firewall\" in the README",
        if *found == 1 { "" } else { "s" },
        if *found == 1 { "it" } else { "any of them" }
    )]
    NobodyReachable {
        /// How many.
        found: usize,
    },
    /// The search reached devices, but none of them accepts a code.
    #[error(
        "connected to {reached} device{} on the local network, but {} an open pairing \
         window{}. A code works only once and only for five minutes: run `rclinc pair start` \
         on the member again and enter the new code",
        if *reached == 1 { "" } else { "s" },
        if *reached == 1 { "it does not have" } else { "none of them has" },
        others(*unreachable)
    )]
    NobodyOpen {
        /// How many were reached.
        reached: usize,
        /// How many others were found, but not reached.
        unreachable: usize,
    },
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
    #[error(
        "that device has no open pairing window. A code works only once and only for five \
         minutes: run `rclinc pair start` there again and enter the new code"
    )]
    NotOpen,
    /// The exchange failed. The code is void.
    #[error("{0}; get a new code with `rclinc pair start`")]
    Failed(#[from] PairingError),
}

/// Says that there are devices of which nothing is known.
fn others(unreachable: usize) -> String {
    match unreachable {
        0 => String::new(),
        count => format!(" ({count} more could not be reached, perhaps because of a firewall)"),
    }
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
        self.open_with(code.clone());
        code
    }

    pub(crate) fn open_with(&self, code: PairingCode) {
        self.state().window.open(code, Instant::now());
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
    closed_by(&connection.close_reason()?)
}

fn closed_by(error: &ConnectionError) -> Option<u32> {
    match error {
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
    /// Enters the code at one device, which may also be at `more` addresses.
    pub(crate) async fn join(
        &self,
        sponsor: PeerAddr,
        more: Vec<SocketAddr>,
    ) -> Result<(), JoinError> {
        let connection = self.connect(sponsor, more).await?;
        self.enter_code(sponsor.device, connection).await
    }

    /// Connects without giving away anything about the code.
    async fn connect(
        &self,
        sponsor: PeerAddr,
        more: Vec<SocketAddr>,
    ) -> Result<Connection, JoinError> {
        let remote = endpoint_addr(&sponsor, &self.relays).ok_or(JoinError::Unreachable)?;
        let remote = more.into_iter().fold(remote, EndpointAddr::with_ip_addr);
        let sponsor = sponsor.device;
        let connect = self.endpoint.connect(remote, PAIR_ALPN);
        timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(|_| JoinError::Unreachable)?
            .map_err(|error| {
                tracing::debug!(peer = %sponsor.short(), %error, "cannot connect for pairing");
                if handshake_error(&error).and_then(closed_by) == Some(close_code::NOT_OPEN) {
                    JoinError::NotOpen
                } else if is_other_device(&error) {
                    JoinError::WrongDevice
                } else {
                    JoinError::Unreachable
                }
            })
    }

    async fn enter_code(&self, sponsor: DeviceId, connection: Connection) -> Result<(), JoinError> {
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
        let refused = || closed_with(connection) == Some(close_code::NOT_OPEN);
        let streams = connection.open_bi().await;
        let (mut send, mut receive) = streams.map_err(|_| match refused() {
            true => JoinError::NotOpen,
            false => JoinError::Unreachable,
        })?;
        // From here on the code may be used up, unless the sponsor says that it did not
        // look at it. So whoever searches must not try it a second time (S9).
        let interrupted = |error| match refused() {
            true => JoinError::NotOpen,
            false => JoinError::Failed(error),
        };
        let (newcomer, pake) = Newcomer::start(&self.code, self.local, sponsor, &mut OsRng);
        write(&mut send, &PairingMessage::Start { pake })
            .await
            .map_err(interrupted)?;
        let reply = read(&mut receive).await;
        let (pake, confirmation) = match reply {
            Ok(PairingMessage::Reply { pake, confirmation }) => (pake, confirmation),
            Err(error @ PairingError::Interrupted) => return Err(interrupted(error)),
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

    /// Enters the code at nearby devices until one accepts it.
    pub(crate) async fn search(&self, nearby: Nearby) -> Result<DeviceId, JoinError> {
        self.search_for(SEARCH_TIME, nearby).await
    }

    /// Connects to all devices at the same time, so that one that does not answer holds up
    /// nobody, but enters the code at one after the other. Never goes on after a device
    /// has used the code: a crowd of fake devices would get one guess each.
    async fn search_for(&self, time: Duration, mut nearby: Nearby) -> Result<DeviceId, JoinError> {
        let end = Instant::now() + time;
        let mut found = BTreeSet::new();
        let mut reached = BTreeSet::new();
        let mut attempts = JoinSet::new();
        let mut changes = true;
        loop {
            for device in nearby.borrow_and_update().iter() {
                if found.insert(*device) {
                    attempts.spawn(self.clone().connect_after(Duration::ZERO, *device));
                }
            }
            // An exchange that has begun may take longer than the search.
            let (device, connection) = tokio::select! {
                () = sleep_until(end.into()) => break,
                changed = nearby.changed(), if changes => {
                    changes = changed.is_ok();
                    continue;
                }
                Some(attempt) = attempts.join_next() => match attempt {
                    Ok(attempt) => attempt,
                    Err(_) => continue,
                },
            };
            let result = match connection {
                Ok(connection) => self.enter_code(device, connection).await,
                Err(error) => Err(error),
            };
            match result {
                Ok(()) => return Ok(device),
                Err(error @ JoinError::Failed(_)) => return Err(error),
                Err(error) => {
                    tracing::debug!(peer = %device.short(), %error, "not the one to pair with");
                    if error == JoinError::NotOpen {
                        reached.insert(device);
                    }
                }
            }
            attempts.spawn(self.clone().connect_after(RETRY_PAUSE, device));
        }
        Err(match (found.len(), reached.len()) {
            (0, _) => JoinError::NobodyFound,
            (found, 0) => JoinError::NobodyReachable { found },
            (found, reached) => JoinError::NobodyOpen {
                reached,
                unreachable: found - reached,
            },
        })
    }

    async fn connect_after(
        self,
        pause: Duration,
        device: DeviceId,
    ) -> (DeviceId, Result<Connection, JoinError>) {
        sleep(pause).await;
        (device, self.connect(device.into(), Vec::new()).await)
    }
}

#[cfg(test)]
mod tests {
    use rclinc_core::DeviceKey;

    use super::*;
    use crate::{Events, MemoryLookup, NetConfig, Network, generate_key};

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

    /// Long enough to try everybody more than once.
    const SHORT_SEARCH: Duration = Duration::from_secs(4);

    #[tokio::test]
    async fn the_search_tells_what_it_found() {
        let lookup = MemoryLookup::new();
        let (closed, _network, mut events) = sponsor(&lookup).await;
        // Nobody knows an address of these.
        let gone = [generate_key().id(), generate_key().id()];
        let joiner = joiner(&lookup, PairingCode::try_from(1).unwrap()).await;
        let search = async |devices: Vec<DeviceId>| {
            let (_sender, nearby) = watch::channel(devices.into_iter().collect());
            let error = joiner.search_for(SHORT_SEARCH, nearby).await.unwrap_err();
            (error, error.to_string())
        };
        let (nobody, unreachable, open, mixed) = tokio::join!(
            search(vec![]),
            search(gone.to_vec()),
            search(vec![closed]),
            search(vec![gone[0], closed, gone[1]]),
        );

        assert_eq!(nobody.0, JoinError::NobodyFound);
        assert!(nobody.1.contains("different networks"), "{}", nobody.1);
        assert!(nobody.1.contains("`rclinc id`") && nobody.1.contains("`--peer <ID>`"));

        assert_eq!(unreachable.0, JoinError::NobodyReachable { found: 2 });
        assert!(
            unreachable.1.contains("found 2 other devices"),
            "{}",
            unreachable.1
        );
        assert!(unreachable.1.contains("\"Firewall\" in the README"));

        let expected = |unreachable| JoinError::NobodyOpen {
            reached: 1,
            unreachable,
        };
        assert_eq!((open.0, mixed.0), (expected(0), expected(2)));
        assert!(open.1.contains("connected to 1 device on"), "{}", open.1);
        assert!(open.1.contains("only once and only for five minutes"));
        assert!(open.1.contains("`rclinc pair start`") && !open.1.contains("more"));
        assert!(
            mixed.1.contains("(2 more could not be reached"),
            "{}",
            mixed.1
        );

        // The device was asked again and again, but its user hears nothing of it.
        assert!(events.try_recv().is_err());
    }

    #[tokio::test]
    async fn the_window_may_open_after_the_search_has_begun() {
        let lookup = MemoryLookup::new();
        let (id, network, mut events) = sponsor(&lookup).await;
        let code = PairingCode::try_from(123_456).unwrap();
        let joiner = joiner(&lookup, code.clone()).await;
        let (_sender, nearby) = watch::channel(BTreeSet::from([id]));
        let member = async {
            // The user takes this long. Nothing is awaited here.
            sleep(Duration::from_secs(5)).await;
            network.open_pairing_with(code);
            match events.recv().await {
                Some(NetEvent::Paired { device, .. }) => network.admit(device, true),
                other => panic!("{other:?}"),
            }
        };
        let both = async { tokio::join!(joiner.search(nearby), member) };
        let (found, ()) = timeout(Duration::from_secs(20), both).await.unwrap();
        assert_eq!(found, Ok(id));
    }

    /// A device that takes what it is given and hangs up, any number of times.
    #[derive(Debug)]
    struct Collector(mpsc::Sender<PairingMessage>);

    impl ProtocolHandler for Collector {
        async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
            if let Ok((_send, mut receive)) = connection.accept_bi().await
                && let Ok(message) = read(&mut receive).await
            {
                let _ = self.0.send(message).await;
            }
            connection.close(close_code::FAILED.into(), b"");
            Ok(())
        }
    }

    #[tokio::test]
    async fn invariant_s9_a_search_never_enters_the_code_twice() {
        let lookup = MemoryLookup::new();
        let config = NetConfig::loopback(lookup.clone());
        let endpoint = config.endpoint(&generate_key()).unwrap();
        let endpoint = endpoint.bind().await.unwrap();
        let address = endpoint
            .bound_sockets()
            .into_iter()
            .fold(iroh::EndpointAddr::new(endpoint.id()), |all, one| {
                all.with_ip_addr(one)
            });
        lookup.set_endpoint_info(address);
        let id = DeviceId::from_bytes(*endpoint.id().as_bytes());
        let (sender, mut entered) = mpsc::channel(8);
        let router = iroh::protocol::Router::builder(endpoint)
            .accept(PAIR_ALPN, Collector(sender))
            .spawn();
        // Another one with an open window, which must not be asked after that.
        let (second, network, mut events) = sponsor(&lookup).await;
        let code = network.open_pairing();
        let other = PairingCode::try_from(u32::from(code) ^ 1).unwrap();
        let joiner = joiner(&lookup, other).await;
        let (sender, nearby) = watch::channel(BTreeSet::from([id]));
        let appear = async {
            let first = entered.recv().await;
            sender.send_modify(|nearby| nearby.extend([second]));
            first
        };
        let (result, first) = tokio::join!(joiner.search(nearby), appear);
        assert_eq!(result, Err(JoinError::Failed(PairingError::Interrupted)));
        assert!(matches!(first, Some(PairingMessage::Start { .. })));
        router.shutdown().await.unwrap();
        assert!(entered.recv().await.is_none(), "entered a second time");
        assert!(events.try_recv().is_err() && network.is_pairing());
    }

    #[tokio::test]
    async fn invariant_s9_the_search_ends_with_the_first_wrong_guess() {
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
