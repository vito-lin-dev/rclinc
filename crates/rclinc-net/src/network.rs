//! The endpoint and the connections to all allowed devices.

use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayUrl, SecretKey, Watcher,
    endpoint::{
        Builder, ConnectError, ConnectOptions, ConnectingError, Connection, ConnectionError,
        TransportErrorCode,
    },
    protocol::{AcceptError, ProtocolHandler, Router},
};
use rclinc_core::{
    ByeReason, CONNECT_TIMEOUT, ContentHash, DeviceId, DeviceKey, DeviceName, FetchError,
    ImageData, Invitation, MAX_RETRY_DELAY, Message, PAIR_ALPN, PairingCode, PairingError,
    PeerAddr, SYNC_ALPN, retry_delay, v2,
};
use tokio::{
    sync::{mpsc, watch},
    task::AbortHandle,
    time::{Instant, sleep, sleep_until, timeout},
};
use zeroize::Zeroizing;

use crate::{
    NetConfig, NetError, PublicDns,
    config::start_mdns,
    connection::{self, End},
    gate::{Gate, GateHook},
    images::{self, Progress},
    pairing::{JoinError, Joiner, Nearby, PairingHandler, Sponsor},
    path::{PathKind, PeerPath},
    registry::{Events, Outgoing, Registry},
    system::Mdns,
};

/// Events that may wait for the consumer before the network slows down.
const EVENT_QUEUE_LENGTH: usize = 64;

/// A connection that ends sooner counts as a failed attempt, so that peers
/// refusing each other do not reconnect every second.
const STABLE_AFTER: Duration = Duration::from_secs(5);

/// How long to leave a device alone after another one answered in its place. iroh sends
/// to every address it knows for a device, and the first answer counts, even if it is
/// the wrong one. It forgets the addresses after a minute without any use.
const FORGET_AFTER: Duration = Duration::from_secs(65);

/// How long a shutdown waits for the goodbyes.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

/// Creates the key of a new device with the operating system's random numbers.
pub fn generate_key() -> DeviceKey {
    DeviceKey::from_bytes(&Zeroizing::new(SecretKey::generate().to_bytes()))
}

/// Something that happened on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    /// Messages can be exchanged with a device, in the version of the protocol that
    /// [`Network::is_second_version`] tells.
    Connected(DeviceId),
    /// The connection to a device is gone.
    Disconnected(DeviceId),
    /// A message arrived over a connection of the first version.
    Message(DeviceId, Message),
    /// A message arrived over a connection of the second version.
    MessageV2(DeviceId, v2::Message),
    /// Data to and from a device with a connection of the second version now travels like this.
    PathChanged(DeviceId, PathKind),
    /// A member answered that it speaks none of our protocols.
    OtherVersion {
        /// The member that was dialed.
        device: DeviceId,
        /// The address set by hand for it, where another program may be instead.
        address: Option<SocketAddr>,
    },
    /// Another device answered at the address set by hand for a member.
    WrongDevice {
        /// The device that should have answered.
        device: DeviceId,
        /// The address set for it.
        address: SocketAddr,
    },
    /// A device outside the group tried to connect.
    NonMemberRejected(DeviceId),
    /// A device sent something that is not a valid message.
    ProtocolViolation(DeviceId, String),
    /// A device proved that it knows the pairing code. It waits for
    /// [`Network::admit`].
    Paired {
        /// The device.
        device: DeviceId,
        /// How it wants to be called.
        name: DeviceName,
    },
    /// A device used up the pairing code without success.
    PairingFailed(DeviceId, PairingError),
}

/// Whom to talk to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peers {
    /// Devices to stay connected with, and where the user says they are.
    pub devices: Vec<PeerAddr>,
    /// Whether they may connect to us. A device without a group only dials.
    pub accept_incoming: bool,
}

/// The task that keeps a device connected.
#[derive(Debug)]
struct Dialer {
    peer: PeerAddr,
    task: AbortHandle,
}

/// A running endpoint. Call [`Network::shutdown`] to stop it.
#[derive(Debug)]
pub struct Network {
    router: Router,
    registry: Arc<Registry>,
    gate: Gate,
    dialers: Mutex<BTreeMap<DeviceId, Dialer>>,
    sponsor: Sponsor,
    /// Devices on the local network, if discovery works there.
    nearby: Option<Nearby>,
    /// Self-hosted relays, where the other members are as well.
    relays: Vec<RelayUrl>,
    /// Only if it is used.
    public_dns: Option<PublicDns>,
    only_first_version: bool,
    /// Ends the pauses of all dialers.
    hurry: watch::Sender<()>,
    /// Passes on what the system says about the network.
    _system: Option<Following>,
}

/// A task that ends together with this.
#[derive(Debug)]
struct Following(AbortHandle);

impl Drop for Following {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Network {
    /// Starts the endpoint. It talks to nobody until [`Network::set_peers`] is
    /// called. Does not wait for a relay, so it also starts offline.
    pub async fn start(key: &DeviceKey, config: &NetConfig) -> Result<(Self, Events), NetError> {
        Self::start_endpoint(key, config, config.endpoint(key)?).await
    }

    /// Starts with an endpoint made from `config` that may have been changed since.
    pub(crate) async fn start_endpoint(
        key: &DeviceKey,
        config: &NetConfig,
        endpoint: Builder,
    ) -> Result<(Self, Events), NetError> {
        let (sender, receiver) = mpsc::channel(EVENT_QUEUE_LENGTH);
        let gate = Gate::default();
        let sponsor = Sponsor::default();
        let hook = GateHook {
            sponsor: sponsor.clone(),
            gate: gate.clone(),
            events: sender.clone(),
        };
        let endpoint = endpoint
            .hooks(hook)
            .bind()
            .await
            .map_err(|error| NetError::Start(error.to_string()))?;
        let hurry = watch::Sender::default();
        let mut mdns = None;
        let nearby = if config.mdns && config.system.is_some() {
            let started = Mdns::start(&endpoint).await.ok();
            started.map(|(started, nearby)| {
                mdns = Some(started);
                nearby
            })
        } else if config.mdns {
            // Fails without a usable network interface; everything else still
            // works.
            start_mdns(&endpoint)
                .await
                .inspect_err(|problem| {
                    tracing::warn!("cannot look for devices on the local network: {problem}");
                })
                .ok()
        } else {
            None
        };
        let system = config.system.as_ref().map(|system| {
            let follow = system.clone().follow(endpoint.clone(), hurry.clone(), mdns);
            Following(tokio::spawn(follow).abort_handle())
        });
        let pairing_handler = PairingHandler {
            local: key.id(),
            sponsor: sponsor.clone(),
            events: sender.clone(),
        };
        let registry = Arc::new(Registry::new(key.id(), sender));
        let handler = SyncHandler {
            registry: registry.clone(),
            gate: gate.clone(),
        };
        let mut router = Router::builder(endpoint);
        // The side that accepts chooses the first of its protocols that the other one offers.
        if !config.only_first_version {
            router = router.accept(v2::SYNC_ALPN, handler.clone());
        }
        let router = router
            .accept(SYNC_ALPN, handler)
            .accept(PAIR_ALPN, pairing_handler)
            .spawn();
        let events = Events::new(receiver, &registry);
        let network = Self {
            router,
            registry,
            gate,
            dialers: Mutex::default(),
            sponsor,
            nearby,
            relays: config.relay.own().to_vec(),
            public_dns: config.dns.then(|| config.public_dns.clone()),
            only_first_version: config.only_first_version,
            hurry,
            _system: system,
        };
        Ok((network, events))
    }

    /// The addresses this endpoint is bound to, for peers on this machine.
    pub fn local_addr(&self) -> EndpointAddr {
        let endpoint = self.router.endpoint();
        endpoint
            .bound_sockets()
            .into_iter()
            .fold(EndpointAddr::new(endpoint.id()), EndpointAddr::with_ip_addr)
    }

    /// All addresses at which this device can currently be reached, as far as it
    /// knows.
    pub fn addresses(&self) -> Vec<SocketAddr> {
        let current = self.router.endpoint().watch_addr().get();
        let bound = self.local_addr();
        let all: BTreeSet<_> = current
            .ip_addrs()
            .chain(bound.ip_addrs())
            .copied()
            .collect();
        let mut all: Vec<_> = all.into_iter().collect();
        all.retain(|address| !address.ip().is_unspecified());
        all
    }

    /// Whether this device could register with the public DNS service. `None` if it does not
    /// use it, or as long as that is not clear. Never contacts it to find out.
    pub fn public_dns(&self) -> Option<bool> {
        self.public_dns.as_ref()?.is_reached()
    }

    /// The relays this device is reachable through, and whether it is connected to them.
    pub fn relays(&self) -> Vec<(String, bool)> {
        let relays = self.router.endpoint().home_relay_status().get();
        let relays = relays.iter();
        relays
            .map(|relay| (relay.url().to_string(), relay.is_connected()))
            .collect()
    }

    /// Updates the membership gate and dials devices that are new or have a new
    /// address. Existing connections are left alone; closing them is up to the
    /// engine.
    pub fn set_peers(&self, peers: &Peers) {
        self.gate.set(peers);
        let mut dialers = self.dialers.lock().unwrap_or_else(PoisonError::into_inner);
        dialers.retain(|_, dialer| {
            let keep = peers.devices.contains(&dialer.peer);
            if !keep {
                // An established connection runs in a task of its own.
                dialer.task.abort();
            }
            keep
        });
        for peer in &peers.devices {
            dialers.entry(peer.device).or_insert_with(|| {
                let endpoint = self.router.endpoint().clone();
                let (registry, gate) = (self.registry.clone(), self.gate.clone());
                let ways = Ways {
                    relays: self.relays.clone(),
                    only_first_version: self.only_first_version,
                    hurry: self.hurry.subscribe(),
                };
                let task = tokio::spawn(keep_connected(endpoint, registry, gate, ways, *peer));
                Dialer {
                    peer: *peer,
                    task: task.abort_handle(),
                }
            });
        }
    }

    /// Whether the connection to a device uses the second version of the protocol. All that is
    /// sent over it has to be in the same version.
    ///
    /// If there is a newer connection than the one reported last, this is about the newer one.
    /// Nothing comes of it, because what is sent for the earlier one is dropped.
    pub fn is_second_version(&self, peer: DeviceId) -> bool {
        self.registry.second_version(peer).is_some()
    }

    /// How data travels to a connected device.
    pub fn path(&self, peer: DeviceId) -> Option<PeerPath> {
        self.registry.path(peer)
    }

    /// Queues a message for a connected device. It is dropped if the connection reported last by
    /// [`Events::recv`] is gone.
    pub fn send(&self, to: DeviceId, message: Message) {
        self.registry.answer(to, Outgoing::Message(message));
    }

    /// The same for a connection of the second version.
    pub fn send_v2(&self, to: DeviceId, message: v2::Message) {
        self.registry.answer(to, Outgoing::MessageV2(message));
    }

    /// Says which images other members can fetch from this device.
    pub fn offer_images(&self, images: BTreeMap<ContentHash, ImageData>) {
        self.registry.offer.set(images);
    }

    /// Fetches the image with this hash and length from a device with a connection of the second
    /// version. Nobody has checked yet that the bytes are what the hash says. `progress` tells how
    /// far it is. Runs independently of `self`, and stops when it is dropped.
    pub fn fetch_image(
        &self,
        from: DeviceId,
        hash: ContentHash,
        length: u32,
        progress: &Progress,
    ) -> impl Future<Output = Result<ImageData, FetchError>> + Send + use<> {
        let progress = progress.clone();
        let connection = self.registry.second_version(from);
        async move {
            let connection = connection.ok_or(FetchError::Interrupted)?;
            images::fetch(connection, hash, length, progress).await
        }
    }

    /// Delivers everything queued so far, says goodbye and disconnects.
    pub fn disconnect(&self, peer: DeviceId, reason: ByeReason) {
        self.registry.answer(peer, Outgoing::Close(reason));
    }

    /// Lets one new device pair with the returned code during the next minutes.
    /// An earlier code becomes void.
    pub fn open_pairing(&self) -> PairingCode {
        self.sponsor.open()
    }

    /// The same with a code that is known before.
    #[cfg(test)]
    pub(crate) fn open_pairing_with(&self, code: PairingCode) {
        self.sponsor.open_with(code);
    }

    /// Stops accepting the pairing code.
    pub fn close_pairing(&self) {
        self.sponsor.close();
    }

    /// Whether the pairing code can still lead to success.
    pub fn is_pairing(&self) -> bool {
        self.sponsor.is_active()
    }

    /// Answers [`NetEvent::Paired`]: whether the device is a member now.
    pub fn admit(&self, device: DeviceId, admitted: bool) {
        self.sponsor.admit(device, admitted);
    }

    /// Enters a pairing code at `sponsor`, or at all devices on the local
    /// network until one accepts it. Returns the sponsor, which has made this
    /// device a member. Runs independently of `self`.
    pub fn join_with_code(
        &self,
        name: DeviceName,
        code: PairingCode,
        sponsor: Option<PeerAddr>,
    ) -> impl Future<Output = Result<DeviceId, JoinError>> + Send + 'static {
        let joiner = self.joiner(name, code);
        let nearby = self.nearby.clone();
        async move {
            match (sponsor, nearby) {
                (Some(sponsor), _) => joiner
                    .join(sponsor, Vec::new())
                    .await
                    .map(|()| sponsor.device),
                (None, Some(nearby)) => joiner.search(nearby).await,
                (None, None) => Err(JoinError::NoDiscovery),
            }
        }
    }

    /// The same for what was scanned. This device is looked for in every way there is, and at the
    /// addresses it has named. Nothing remembers those for later.
    pub fn join_with_invitation(
        &self,
        name: DeviceName,
        invitation: &Invitation,
    ) -> impl Future<Output = Result<DeviceId, JoinError>> + Send + 'static {
        let joiner = self.joiner(name, invitation.code().clone());
        let sponsor = invitation.device();
        let addresses = invitation.addresses().to_vec();
        async move {
            joiner
                .join(sponsor.into(), addresses)
                .await
                .map(|()| sponsor)
        }
    }

    fn joiner(&self, name: DeviceName, code: PairingCode) -> Joiner {
        Joiner {
            endpoint: self.router.endpoint().clone(),
            relays: self.relays.clone(),
            local: self.registry.local(),
            name,
            code,
        }
    }

    /// Says goodbye to everyone and stops the endpoint. Keep receiving events
    /// or drop the receiver while this runs.
    pub async fn shutdown(self) {
        self.close_pairing();
        self.set_peers(&Peers::default());
        self.registry.close_all(ByeReason::Shutdown);
        let _ = timeout(SHUTDOWN_TIMEOUT, self.registry.all_disconnected()).await;
        if let Err(error) = self.router.shutdown().await {
            tracing::warn!(%error, "the network did not shut down cleanly");
        }
    }
}

/// Accepts incoming sync connections of both versions.
#[derive(Debug, Clone)]
struct SyncHandler {
    registry: Arc<Registry>,
    gate: Gate,
}

impl ProtocolHandler for SyncHandler {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        connection::run(self.registry.clone(), self.gate.clone(), connection).await;
        Ok(())
    }
}

/// What is the same for every device that is dialed.
struct Ways {
    relays: Vec<RelayUrl>,
    only_first_version: bool,
    /// Says when trying again makes sense at once.
    hurry: watch::Receiver<()>,
}

/// Dials a device and offers both versions of the protocol. The other side chooses.
async fn connect(
    endpoint: &Endpoint,
    target: EndpointAddr,
    only_first_version: bool,
) -> Result<Connection, ConnectError> {
    if only_first_version {
        return endpoint.connect(target, SYNC_ALPN).await;
    }
    let options = ConnectOptions::new().with_additional_alpns(vec![SYNC_ALPN.to_vec()]);
    let connecting = endpoint.connect_with_opts(target, v2::SYNC_ALPN, options);
    Ok(connecting.await?.await?)
}

/// Dials `peer` whenever there is no connection to it, with growing pauses
/// between failures.
///
/// The pause does not grow after a refusal as a duplicate. If there is no other
/// connection here, the other side has not noticed yet that the old one is
/// dead, for example because this device crashed. It will accept a new one
/// soon, and longer pauses would miss the moment.
async fn keep_connected(
    endpoint: Endpoint,
    registry: Arc<Registry>,
    gate: Gate,
    mut ways: Ways,
    peer: PeerAddr,
) {
    let (Some(remote), Some(remote_elsewhere)) = (
        endpoint_addr(&peer, &ways.relays),
        endpoint_addr(&peer.device.into(), &ways.relays),
    ) else {
        tracing::warn!(peer = %peer.device.short(), "not a usable device id");
        return;
    };
    let PeerAddr {
        device: peer,
        address,
    } = peer;
    let (mut warned, mut mistaken) = (false, false);
    let mut failures: u32 = 0;
    loop {
        if let Some(time) = registry.forgotten_at(peer) {
            sleep_until(time).await;
        }
        registry.disconnected(peer).await;
        let (mut stable, mut duplicate, mut hopeless) = (false, false, false);
        // If somebody else was at the address, every other attempt goes without it, so
        // that the device can be found in other ways.
        let target = if mistaken {
            remote_elsewhere.clone()
        } else {
            remote.clone()
        };
        mistaken = false;
        let connecting = connect(&endpoint, target, ways.only_first_version);
        match timeout(CONNECT_TIMEOUT, connecting).await {
            Ok(Ok(connection)) => {
                let started = Instant::now();
                // Runs in its own task, so that it can finish its goodbye even
                // if this dialer is stopped.
                let run = connection::run(registry.clone(), gate.clone(), connection);
                duplicate = tokio::spawn(run)
                    .await
                    .is_ok_and(|end| end == End::Duplicate);
                stable = started.elapsed() >= STABLE_AFTER;
            }
            Ok(Err(error)) => {
                tracing::debug!(peer = %peer.short(), %error, "cannot connect");
                hopeless = is_other_version(&error);
                if hopeless {
                    registry.report_other_version(peer, address).await;
                }
                let other = is_other_device(&error) && !hopeless;
                // Another program at the address may also give the answer of another version.
                let suspicious = other || hopeless || failures >= 2 && is_refusal(&error);
                if let Some(address) = address.filter(|_| suspicious) {
                    mistaken = true;
                    registry.mistaken(peer, Instant::now() + FORGET_AFTER);
                    // Once is enough: this can go on for as long as the daemon runs.
                    if other && !std::mem::replace(&mut warned, true) {
                        registry.report_wrong_device(peer, address).await;
                    }
                }
            }
            Err(_) => tracing::debug!(peer = %peer.short(), "connecting timed out"),
        }
        failures = if stable || duplicate {
            0
        } else {
            failures.saturating_add(1)
        };
        if duplicate {
            tracing::debug!(peer = %peer.short(), "the other side still has a connection");
        }
        tokio::select! {
            () = sleep(pause(hopeless, failures)) => {}
            Ok(()) = ways.hurry.changed() => failures = 0,
        }
    }
}

/// What iroh needs to dial a device, which may be connected to any of `relays`. This
/// does not replace the other ways to find it: iroh starts those as well.
pub(crate) fn endpoint_addr(peer: &PeerAddr, relays: &[RelayUrl]) -> Option<EndpointAddr> {
    let id = EndpointId::from_bytes(peer.device.as_bytes()).ok()?;
    let ip = peer.address.into_iter();
    let address = ip.fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr);
    let relays = relays.iter().cloned();
    Some(relays.fold(address, EndpointAddr::with_relay_url))
}

/// Why a handshake failed, if it got as far as one.
pub(crate) fn handshake_error(error: &ConnectError) -> Option<&ConnectionError> {
    let ConnectError::Connecting { source, .. } = error else {
        return None;
    };
    let ConnectingError::ConnectionError { source, .. } = source else {
        return None;
    };
    Some(source)
}

/// How long to wait after so many failures in a row.
fn pause(is_other_version: bool, failures: u32) -> Duration {
    if is_other_version {
        // Somebody has to install another version first.
        return MAX_RETRY_DELAY;
    }
    retry_delay(failures.saturating_sub(1))
}

/// Whether the other side has answered that it speaks none of the protocols that were offered.
/// That is alert 120 of TLS, which RFC 9001 (8.1) demands and which means nothing else. Every
/// version of rclinc has a list of protocols from its first moment on, so one of the same version
/// never says this. The answer comes before the proof of who gives it.
fn is_other_version(error: &ConnectError) -> bool {
    const NO_APPLICATION_PROTOCOL: u64 = 0x100 + 120;
    matches!(
        handshake_error(error),
        Some(ConnectionError::ConnectionClosed(close))
            if u64::from(close.error_code) == NO_APPLICATION_PROTOCOL
    )
}

/// Whether something else than the expected device answered: another key, or a program
/// that does not speak our protocol. With the right device, TLS cannot fail.
pub(crate) fn is_other_device(error: &ConnectError) -> bool {
    let is_tls = |code: TransportErrorCode| (0x100..0x200).contains(&u64::from(code));
    match handshake_error(error) {
        Some(ConnectionError::TransportError(error)) => is_tls(error.code),
        Some(ConnectionError::ConnectionClosed(close)) => is_tls(close.error_code),
        Some(ConnectionError::VersionMismatch) => true,
        _ => false,
    }
}

/// Whether something answered that does not want the connection. This can also be the
/// right device while it shuts down.
fn is_refusal(error: &ConnectError) -> bool {
    use ConnectionError::{ConnectionClosed, Reset, TransportError};
    let error = handshake_error(error);
    matches!(error, Some(TransportError(_) | ConnectionClosed(_) | Reset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_version_is_not_asked_again_and_again() {
        for failures in [0, 1, 9] {
            assert_eq!(pause(true, failures), Duration::from_secs(60));
        }
        assert!(pause(false, 1) < Duration::from_secs(10));
        assert!(pause(false, 2) <= MAX_RETRY_DELAY);
    }
}
