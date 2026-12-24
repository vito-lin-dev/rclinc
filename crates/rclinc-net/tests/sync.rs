//! Endpoints talking to each other over the loopback interface.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{ApplicationClose, Connection, ConnectionError, presets},
};
use rclinc_core::{
    Action, ClipText, Command, DeviceId, DeviceKey, DeviceName, Engine, Event, GroupStatus, Input,
    PersistentState, SYNC_ALPN,
};
use rclinc_net::{MemoryLookup, NetConfig, NetEvent, Network, Peers, RelayChoice};
use tokio::{sync::mpsc, time::timeout};

const PATIENCE: Duration = Duration::from_secs(20);

fn key(n: u8) -> DeviceKey {
    DeviceKey::from_bytes(&[n; 32])
}

fn name(n: u8) -> DeviceName {
    DeviceName::new(format!("device {n}")).unwrap()
}

/// An engine driven by a real endpoint.
struct Node {
    engine: Engine,
    network: Network,
    events: mpsc::Receiver<NetEvent>,
    log: Vec<Event>,
    clipboard: Vec<String>,
}

impl Node {
    async fn start(n: u8, lookup: &MemoryLookup) -> Self {
        let config = NetConfig::loopback(lookup.clone());
        let (network, events) = Network::start(&key(n), &config).await.unwrap();
        lookup.set_endpoint_info(network.local_addr());
        Self {
            engine: Engine::new(key(n), PersistentState::new(name(n))).unwrap(),
            network,
            events,
            log: Vec::new(),
            clipboard: Vec::new(),
        }
    }

    fn command(&mut self, command: Command) {
        let actions = self.engine.execute(command).unwrap();
        self.run(actions);
    }

    fn run(&mut self, actions: Vec<Action>) {
        self.network.set_peers(&Peers {
            devices: self.engine.allowed_peers(),
            accept_incoming: self.engine.status() == GroupStatus::Member,
        });
        for action in actions {
            match action {
                Action::SaveState => {}
                Action::WriteClipboard(text) => self.clipboard.push(text.as_str().to_owned()),
                Action::Send { to, message } => {
                    for peer in to {
                        self.network.send(peer, message.clone());
                    }
                }
                Action::Disconnect { peer, reason } => self.network.disconnect(peer, reason),
                Action::Event(event) => self.log.push(event),
            }
        }
    }

    async fn next(&mut self) {
        let input = match self.events.recv().await.unwrap() {
            NetEvent::Connected(peer) => Input::PeerConnected(peer),
            NetEvent::Disconnected(peer) => Input::PeerDisconnected(peer),
            NetEvent::Message(from, message) => Input::MessageReceived { from, message },
            NetEvent::NonMemberRejected(device) => {
                self.log.push(Event::NonMemberRejected { device });
                return;
            }
            NetEvent::ProtocolViolation(peer, problem) => {
                self.log.push(Event::ProtocolViolation { peer, problem });
                return;
            }
            other => panic!("{other:?}"),
        };
        let actions = self.engine.handle(input);
        self.run(actions);
    }
}

/// Runs both nodes until `done`, failing the test if that takes too long.
async fn drive(a: &mut Node, b: &mut Node, done: impl Fn(&Node, &Node) -> bool) {
    let work = async {
        while !done(a, b) {
            tokio::select! {
                () = a.next() => {}
                () = b.next() => {}
            }
        }
    };
    timeout(PATIENCE, work).await.unwrap();
}

fn synced(a: &Node, b: &Node) -> bool {
    a.engine.is_synced_with(&b.engine.id()) && b.engine.is_synced_with(&a.engine.id())
}

/// Two devices of one group, connected and settled.
async fn pair() -> (Node, Node) {
    let lookup = MemoryLookup::new();
    let mut a = Node::start(1, &lookup).await;
    let mut b = Node::start(2, &lookup).await;
    a.command(Command::Init { name: None });
    a.command(Command::AddMember {
        device: key(2).id(),
        name: name(2),
    });
    b.command(Command::Join(key(1).id()));
    drive(&mut a, &mut b, synced).await;
    (a, b)
}

/// A bare endpoint without any of our checks, connecting to `target`.
async fn raw_connection(n: u8, target: &Network) -> (Endpoint, Connection) {
    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&key(n).to_bytes()))
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let address = target.local_addr();
    let connection = timeout(PATIENCE, endpoint.connect(address, SYNC_ALPN));
    let connection = connection.await.unwrap().unwrap();
    (endpoint, connection)
}

async fn close_code(connection: &Connection) -> u64 {
    match timeout(PATIENCE, connection.closed()).await.unwrap() {
        ConnectionError::ApplicationClosed(ApplicationClose { error_code, .. }) => {
            error_code.into_inner()
        }
        other => panic!("unexpected end: {other}"),
    }
}

#[tokio::test]
async fn two_endpoints_join_and_exchange_items() {
    let (mut a, mut b) = pair().await;
    assert_eq!(b.engine.status(), GroupStatus::Member);

    a.command(Command::Push(ClipText::new("from a")));
    drive(&mut a, &mut b, |_, b| b.clipboard == ["from a"]).await;
    b.command(Command::Push(ClipText::new("from b")));
    drive(&mut a, &mut b, |a, _| a.clipboard == ["from b"]).await;
    assert_eq!(a.engine.history(), b.engine.history());

    // Dropping the receivers lets both shut down without a consumer.
    drop((a.events, b.events));
    tokio::join!(a.network.shutdown(), b.network.shutdown());
}

#[tokio::test]
async fn a_revoked_device_still_receives_the_news() {
    let (mut a, mut b) = pair().await;
    a.command(Command::Revoke {
        device: key(2).id(),
        cascade: false,
    });
    drive(&mut a, &mut b, |_, b| {
        b.engine.status() == GroupStatus::Revoked
    })
    .await;
    assert!(b.log.contains(&Event::LocalDeviceRevoked));
    drop((a.events, b.events));
    tokio::join!(a.network.shutdown(), b.network.shutdown());
}

#[tokio::test]
async fn invariant_s3_non_members_are_refused_before_any_message() {
    let lookup = MemoryLookup::new();
    let mut node = Node::start(1, &lookup).await;
    node.command(Command::Init { name: None });

    let (endpoint, connection) = raw_connection(9, &node.network).await;
    // A pushy stranger that does not wait for the verdict.
    if let Ok((mut send, _)) = connection.open_bi().await {
        let _ = send.write_all(&[0, 0, 0, 1, 0]).await;
    }
    assert_eq!(close_code(&connection).await, 1);

    let event = timeout(PATIENCE, node.events.recv()).await.unwrap();
    assert_eq!(event, Some(NetEvent::NonMemberRejected(key(9).id())));
    drop(endpoint);
    let mut events = node.events;
    node.network.shutdown().await;
    // Nothing else ever reached the consumer.
    assert_eq!(events.recv().await, None);
}

#[tokio::test]
async fn invariant_s6_an_oversized_length_ends_the_connection() {
    let member: DeviceId = key(2).id();
    let config = NetConfig::loopback(MemoryLookup::new());
    let (network, mut events) = Network::start(&key(1), &config).await.unwrap();
    network.set_peers(&Peers {
        devices: vec![member],
        accept_incoming: true,
    });

    let (_endpoint, connection) = raw_connection(2, &network).await;
    let (mut send, _receive) = connection.open_bi().await.unwrap();
    // Only the header is sent. The verdict therefore cannot depend on having
    // read, or made room for, the four gigabytes it announces.
    send.write_all(&[0xff; 4]).await.unwrap();
    assert_eq!(close_code(&connection).await, 3);

    let mut seen = Vec::new();
    while !matches!(seen.last(), Some(NetEvent::Disconnected(_))) {
        seen.push(timeout(PATIENCE, events.recv()).await.unwrap().unwrap());
    }
    assert!(matches!(
        seen[..],
        [
            NetEvent::Connected(_),
            NetEvent::ProtocolViolation(..),
            NetEvent::Disconnected(_)
        ]
    ));
    drop(events);
    network.shutdown().await;
}

#[tokio::test]
async fn an_unreachable_relay_does_not_delay_the_start() {
    let config = NetConfig {
        relay: RelayChoice::Custom(vec!["https://127.0.0.1:9".parse().unwrap()]),
        ..NetConfig::loopback(MemoryLookup::new())
    };
    let key = key(1);
    let started = timeout(Duration::from_secs(5), Network::start(&key, &config));
    let (network, _events) = started.await.unwrap().unwrap();
    assert_eq!(
        network.local_addr().id,
        EndpointId::from_bytes(key.id().as_bytes()).unwrap()
    );
    network.shutdown().await;
}
