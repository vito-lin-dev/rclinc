//! Keeps track of the one connection per device and orders its events.

use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use iroh::endpoint::Connection;
use rclinc_core::{ByeReason, DeviceId, Keep, Message, choose_connection, v2};
use tokio::{
    sync::{mpsc, watch},
    time::Instant,
};

use crate::{images::Offer, network::NetEvent, path::PeerPath};

/// Messages that may wait for a slow connection. A peer that falls further
/// behind is disconnected and catches up through the opening exchange.
const QUEUE_LENGTH: usize = 64;

/// Work for the writer of a connection.
#[derive(Debug)]
pub(crate) enum Outgoing {
    Message(Message),
    MessageV2(v2::Message),
    Close(ByeReason),
}

/// The connection currently in use for a device.
#[derive(Debug)]
struct Current {
    id: u64,
    dialer: DeviceId,
    since: Instant,
    queue: mpsc::Sender<Outgoing>,
    /// To look at its path. Only absent in unit tests.
    connection: Option<Connection>,
}

/// A connection's claim to be the current one for its device.
#[derive(Debug)]
pub(crate) struct Registration {
    id: u64,
    pub(crate) peer: DeviceId,
    pub(crate) queue: mpsc::Receiver<Outgoing>,
}

/// Connections by device.
///
/// All events go through the registry. It sends them while holding its lock
/// and only for the current connection, so consumers see, for every device, a
/// clean alternation of connected, messages and disconnected.
#[derive(Debug)]
pub(crate) struct Registry {
    local: DeviceId,
    current: Mutex<BTreeMap<DeviceId, Current>>,
    connected: watch::Sender<BTreeSet<DeviceId>>,
    events: mpsc::Sender<NetEvent>,
    next_id: AtomicU64,
    unheard: Arc<Unheard>,
    /// When iroh will have forgotten a wrong address of a device.
    forgotten: Mutex<BTreeMap<DeviceId, Instant>>,
    /// What other devices can fetch.
    pub(crate) offer: Offer,
}

impl Registry {
    pub(crate) fn new(local: DeviceId, events: mpsc::Sender<NetEvent>) -> Self {
        Self {
            local,
            current: Mutex::default(),
            connected: watch::Sender::default(),
            events,
            next_id: AtomicU64::new(0),
            unheard: Arc::default(),
            forgotten: Mutex::default(),
            offer: Offer::default(),
        }
    }

    /// Id of this device.
    pub(crate) fn local(&self) -> DeviceId {
        self.local
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<DeviceId, Current>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes a connection the current one. Returns `None` if the existing
    /// connection is kept instead.
    pub(crate) async fn register(
        &self,
        peer: DeviceId,
        dialer: DeviceId,
        connection: Option<Connection>,
    ) -> Option<Registration> {
        let mut permits = self.events.reserve_many(2).await.ok()?;
        let mut current = self.lock();
        if let Some(existing) = current.get(&peer) {
            if choose_connection(
                self.local,
                peer,
                existing.dialer,
                existing.since.elapsed(),
                dialer,
            ) == Keep::Existing
            {
                return None;
            }
            // Dropping the old queue tells the old connection to close.
            permits.next()?.send(NetEvent::Disconnected(peer));
        }
        // Counted first, because the consumer may hear of it at once.
        self.unheard.announce(peer);
        permits.next()?.send(NetEvent::Connected(peer));
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, queue) = mpsc::channel(QUEUE_LENGTH);
        current.insert(
            peer,
            Current {
                id,
                dialer,
                since: Instant::now(),
                queue: sender,
                connection,
            },
        );
        self.connected.send_modify(|connected| {
            connected.insert(peer);
        });
        Some(Registration { id, peer, queue })
    }

    /// Reports the end of a connection, unless it was replaced before.
    pub(crate) async fn unregister(&self, registration: Registration) {
        let Ok(permit) = self.events.reserve().await else {
            return;
        };
        let peer = registration.peer;
        let mut current = self.lock();
        if current.get(&peer).is_some_and(|c| c.id == registration.id) {
            current.remove(&peer);
            permit.send(NetEvent::Disconnected(peer));
            self.connected.send_modify(|connected| {
                connected.remove(&peer);
            });
        }
    }

    /// Passes on an event of a connection. Returns `false` if the connection
    /// is no longer the current one and should end.
    pub(crate) async fn emit(&self, registration: u64, peer: DeviceId, event: NetEvent) -> bool {
        let Ok(permit) = self.events.reserve().await else {
            return false;
        };
        let current = self.lock();
        let is_current = current.get(&peer).is_some_and(|c| c.id == registration);
        if is_current {
            permit.send(event);
        }
        is_current
    }

    /// Remembers that iroh knows a wrong address of `device` until then.
    pub(crate) fn mistaken(&self, device: DeviceId, until: Instant) {
        let forgotten = self.forgotten.lock();
        let mut forgotten = forgotten.unwrap_or_else(PoisonError::into_inner);
        forgotten.insert(device, until);
    }

    /// When it makes sense to dial `device` again, if not now.
    pub(crate) fn forgotten_at(&self, device: DeviceId) -> Option<Instant> {
        let forgotten = self.forgotten.lock();
        let forgotten = forgotten.unwrap_or_else(PoisonError::into_inner);
        let time = forgotten.get(&device).copied();
        time.filter(|time| *time > Instant::now())
    }

    /// Reports that another device answered at the address set for `device`.
    pub(crate) async fn report_wrong_device(&self, device: DeviceId, address: SocketAddr) {
        let event = NetEvent::WrongDevice { device, address };
        let _ = self.events.send(event).await;
    }

    /// Reports that `device` speaks none of our protocols.
    pub(crate) async fn report_other_version(&self, device: DeviceId, address: Option<SocketAddr>) {
        let event = NetEvent::OtherVersion { device, address };
        let _ = self.events.send(event).await;
    }

    /// Queues work from the consumer of the events. As long as it has not heard of the current
    /// connection, it means an earlier one, and the work is dropped: on the new connection, it
    /// would arrive before the `Hello`, which breaks the protocol.
    pub(crate) fn answer(&self, peer: DeviceId, work: Outgoing) {
        // No connection can be registered between the look and the queueing.
        let mut current = self.lock();
        if !self.unheard.contains(peer) {
            Self::queue(&mut current, peer, work);
        }
    }

    /// Queues work for the connection to `peer`. A connection whose queue is
    /// full is given up.
    fn queue(current: &mut BTreeMap<DeviceId, Current>, peer: DeviceId, work: Outgoing) {
        let Some(connection) = current.get_mut(&peer) else {
            return;
        };
        if connection.queue.try_send(work).is_err() {
            tracing::warn!(peer = %peer.short(), "connection is too slow, closing it");
            // Replacing the queue drops the old sender, which ends the writer.
            connection.queue = mpsc::channel(1).0;
        }
    }

    /// The connection to `peer`, if it uses the second version of the protocol.
    pub(crate) fn second_version(&self, peer: DeviceId) -> Option<Connection> {
        let connection = self.lock().get(&peer)?.connection.clone()?;
        (connection.alpn() == v2::SYNC_ALPN).then_some(connection)
    }

    /// The path the connection to `peer` uses.
    pub(crate) fn path(&self, peer: DeviceId) -> Option<PeerPath> {
        let connection = self.lock().get(&peer)?.connection.clone()?;
        PeerPath::of(&connection)
    }

    /// Asks all connections to say goodbye.
    pub(crate) fn close_all(&self, reason: ByeReason) {
        let mut current = self.lock();
        let peers: Vec<_> = current.keys().copied().collect();
        for peer in peers {
            Self::queue(&mut current, peer, Outgoing::Close(reason));
        }
    }

    /// Waits until there is no connection to `peer`.
    pub(crate) async fn disconnected(&self, peer: DeviceId) {
        let mut connected = self.connected.subscribe();
        let _ = connected.wait_for(|set| !set.contains(&peer)).await;
    }

    /// Waits until no connection is left.
    pub(crate) async fn all_disconnected(&self) {
        let mut connected = self.connected.subscribe();
        let _ = connected.wait_for(BTreeSet::is_empty).await;
    }
}

/// How many connections of each device were announced to a consumer that has not heard of them
/// yet.
#[derive(Debug, Default)]
struct Unheard(Mutex<BTreeMap<DeviceId, usize>>);

impl Unheard {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<DeviceId, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn announce(&self, peer: DeviceId) {
        *self.lock().entry(peer).or_default() += 1;
    }

    fn contains(&self, peer: DeviceId) -> bool {
        self.lock().contains_key(&peer)
    }

    /// Notes that the consumer has received `event`.
    fn hear(&self, event: &NetEvent) {
        let NetEvent::Connected(peer) = event else {
            return;
        };
        let mut counts = self.lock();
        if let Some(count) = counts.get_mut(peer) {
            *count -= 1;
            if *count == 0 {
                counts.remove(peer);
            }
        }
    }
}

/// The events of a [`Network`](crate::Network), in order.
#[derive(Debug)]
pub struct Events {
    receiver: mpsc::Receiver<NetEvent>,
    // Not the registry: it holds a sender, and the events would never end.
    unheard: Arc<Unheard>,
}

impl Events {
    pub(crate) fn new(receiver: mpsc::Receiver<NetEvent>, registry: &Registry) -> Self {
        let unheard = registry.unheard.clone();
        Self { receiver, unheard }
    }

    /// Waits for the next event; `None` after the network was shut down. Nothing is lost if the
    /// future is dropped.
    ///
    /// What is sent to a device is meant for the connection that was reported last. If there is
    /// a newer one by then, it is dropped.
    pub async fn recv(&mut self) -> Option<NetEvent> {
        let event = self.receiver.recv().await?;
        self.unheard.hear(&event);
        Some(event)
    }

    /// The next event, if it is there already.
    pub fn try_recv(&mut self) -> Result<NetEvent, mpsc::error::TryRecvError> {
        let event = self.receiver.try_recv()?;
        self.unheard.hear(&event);
        Ok(event)
    }
}

impl Registration {
    pub(crate) fn id(&self) -> u64 {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: DeviceId = DeviceId::from_bytes([1; 32]);
    const LARGE: DeviceId = DeviceId::from_bytes([2; 32]);

    fn drain(events: &mut mpsc::Receiver<NetEvent>) -> Vec<NetEvent> {
        std::iter::from_fn(|| events.try_recv().ok()).collect()
    }

    #[tokio::test]
    async fn a_replaced_connection_goes_silent() {
        let (sender, mut events) = mpsc::channel(16);
        let registry = Registry::new(SMALL, sender);
        let mut old = registry.register(LARGE, LARGE, None).await.unwrap();
        let new = registry.register(LARGE, SMALL, None).await.unwrap();
        assert!(old.queue.recv().await.is_none(), "told to close");

        let message = || NetEvent::Message(LARGE, Message::HistoryItems(Vec::new()));
        assert!(!registry.emit(old.id(), LARGE, message()).await);
        registry.unregister(old).await;
        assert!(registry.emit(new.id(), LARGE, message()).await);
        assert_eq!(
            drain(&mut events),
            [
                NetEvent::Connected(LARGE),
                NetEvent::Disconnected(LARGE),
                NetEvent::Connected(LARGE),
                message(),
            ]
        );
    }

    #[tokio::test]
    async fn an_answer_does_not_go_to_a_later_connection() {
        let (sender, receiver) = mpsc::channel(16);
        let registry = Registry::new(SMALL, sender);
        let mut events = Events::new(receiver, &registry);
        let answer = || Outgoing::Message(Message::HistoryItems(Vec::new()));

        let mut first = registry.register(LARGE, LARGE, None).await.unwrap();
        assert_eq!(events.recv().await, Some(NetEvent::Connected(LARGE)));
        registry.answer(LARGE, answer());
        assert!(first.queue.try_recv().is_ok());

        // Two more connections, one of which has ended, before the consumer looks again.
        let second = registry.register(LARGE, SMALL, None).await.unwrap();
        registry.unregister(second).await;
        let mut third = registry.register(LARGE, SMALL, None).await.unwrap();
        for event in [
            NetEvent::Disconnected(LARGE),
            NetEvent::Connected(LARGE),
            NetEvent::Disconnected(LARGE),
            NetEvent::Connected(LARGE),
        ] {
            registry.answer(LARGE, answer());
            registry.answer(LARGE, Outgoing::Close(ByeReason::ProtocolError));
            assert!(third.queue.try_recv().is_err(), "before {event:?}");
            assert_eq!(events.recv().await, Some(event));
        }
        registry.answer(LARGE, answer());
        assert!(third.queue.try_recv().is_ok());
    }

    #[tokio::test]
    async fn everyone_is_told_of_the_end_even_before_the_consumer_knows_them() {
        let (sender, _events) = mpsc::channel(16);
        let registry = Registry::new(SMALL, sender);
        let mut connection = registry.register(LARGE, SMALL, None).await.unwrap();
        registry.close_all(ByeReason::Shutdown);
        let work = connection.queue.try_recv();
        assert!(matches!(work, Ok(Outgoing::Close(ByeReason::Shutdown))));
    }

    #[tokio::test]
    async fn the_losing_duplicate_leaves_no_trace() {
        let (sender, mut events) = mpsc::channel(16);
        let registry = Registry::new(SMALL, sender);
        let _kept = registry.register(LARGE, SMALL, None).await.unwrap();
        assert!(registry.register(LARGE, LARGE, None).await.is_none());
        assert_eq!(drain(&mut events), [NetEvent::Connected(LARGE)]);
    }

    #[tokio::test]
    async fn a_connection_that_cannot_keep_up_is_closed() {
        let (sender, receiver) = mpsc::channel(16);
        let registry = Registry::new(SMALL, sender);
        let mut events = Events::new(receiver, &registry);
        let mut slow = registry.register(LARGE, SMALL, None).await.unwrap();
        assert_eq!(events.recv().await, Some(NetEvent::Connected(LARGE)));
        for _ in 0..=QUEUE_LENGTH {
            registry.answer(LARGE, Outgoing::Message(Message::HistoryItems(Vec::new())));
        }
        let mut delivered = 0;
        while slow.queue.recv().await.is_some() {
            delivered += 1;
        }
        assert_eq!(delivered, QUEUE_LENGTH);
    }
}
