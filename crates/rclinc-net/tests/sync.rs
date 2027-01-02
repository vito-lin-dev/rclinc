//! Endpoints talking to each other over the loopback interface.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{net::SocketAddr, time::Duration};

use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{ApplicationClose, Connection, ConnectionError, presets},
};
use rclinc_core::{ClipText, Command, DeviceId, Event, GroupStatus, PeerAddr, SYNC_ALPN};
use rclinc_net::{
    EndpointAddr, Events, MemoryLookup, NetConfig, NetEvent, Network, PathKind, Peers, RelayChoice,
    SystemNetwork,
};
use support::{Node, PATIENCE, drive, join, key};
use tokio::time::timeout;

/// Two devices of one group, connected and settled.
async fn pair() -> (Node, Node) {
    let lookup = MemoryLookup::new();
    let mut a = Node::start(1, &lookup).await;
    let mut b = Node::start(2, &lookup).await;
    join(&mut a, &mut b).await;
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
    for (node, peer) in [(&a, &b), (&b, &a)] {
        let path = node.network.path(peer.engine.id()).unwrap();
        assert_eq!(path.kind, PathKind::Direct);
        let there = peer.network.addresses();
        assert_eq!(path.remote, there[0].to_string());
        assert!(path.rtt < PATIENCE);
        assert_eq!(node.network.path(key(9).id()), None);
    }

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
        devices: vec![member.into()],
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

/// After a crash, the other side needs a while to notice that the old
/// connection is dead. Until then it refuses the new one as a duplicate.
#[tokio::test]
async fn a_device_refused_as_a_duplicate_keeps_trying() {
    let refuser = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&key(1).to_bytes()))
        .alpns(vec![SYNC_ALPN.to_vec()])
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let lookup = MemoryLookup::new();
    let address = EndpointAddr::new(refuser.id()).with_ip_addr(refuser.bound_sockets()[0]);
    lookup.set_endpoint_info(address);
    let config = NetConfig::loopback(lookup);
    let (network, _events) = Network::start(&key(2), &config).await.unwrap();
    network.set_peers(&Peers {
        devices: vec![key(1).id().into()],
        accept_incoming: true,
    });
    let refuse_five_times = async {
        for _ in 0..5 {
            let connection = refuser.accept().await.unwrap().await.unwrap();
            connection.close(2u32.into(), b"duplicate");
        }
    };
    // With growing pauses the fifth attempt would come after 15 seconds.
    timeout(Duration::from_secs(10), refuse_five_times)
        .await
        .unwrap();
}

/// Nobody should have to wait for the next attempt after the phone has found another network.
#[tokio::test]
async fn a_change_of_the_network_ends_the_pauses_between_attempts() {
    let refuser = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&key(1).to_bytes()))
        .alpns(vec![SYNC_ALPN.to_vec()])
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let system = SystemNetwork::default();
    let config = NetConfig {
        system: Some(system.clone()),
        ..NetConfig::loopback(MemoryLookup::new())
    };
    let (network, _events) = Network::start(&key(2), &config).await.unwrap();
    network.set_peers(&Peers {
        devices: vec![PeerAddr {
            device: key(1).id(),
            address: Some(refuser.bound_sockets()[0]),
        }],
        accept_incoming: true,
    });
    let refuse_six_times = async {
        for _ in 0..6 {
            let connection = refuser.accept().await.unwrap().await.unwrap();
            connection.close(99u32.into(), b"no");
            system.changed(Vec::new());
        }
    };
    // With growing pauses, the sixth attempt would come after 31 seconds.
    timeout(Duration::from_secs(15), refuse_six_times)
        .await
        .unwrap();
}

/// A network whose only peer is device 1, at `address`.
async fn dial(lookup: MemoryLookup, address: SocketAddr) -> Running {
    let config = NetConfig::loopback(lookup);
    let (network, events) = Network::start(&key(2), &config).await.unwrap();
    network.set_peers(&Peers {
        devices: vec![PeerAddr {
            device: key(1).id(),
            address: Some(address),
        }],
        accept_incoming: true,
    });
    (network, events)
}

async fn next_event(events: &mut Events) -> NetEvent {
    timeout(PATIENCE, events.recv()).await.unwrap().unwrap()
}

type Running = (Network, Events);

/// The devices 1 and 3, both waiting for device 2. Only the first is the right one.
async fn targets() -> (Running, Running) {
    let start = async |n: u8| {
        let config = NetConfig::loopback(MemoryLookup::new());
        let (network, events) = Network::start(&key(n), &config).await.unwrap();
        network.set_peers(&Peers {
            devices: vec![key(2).id().into()],
            accept_incoming: true,
        });
        (network, events)
    };
    tokio::join!(start(1), start(3))
}

#[tokio::test]
async fn invariant_s3_an_address_does_not_replace_the_key() {
    let (_right, (wrong, _wrong)) = targets().await;
    let address = wrong.addresses()[0];
    let (network, mut events) = dial(MemoryLookup::new(), address).await;
    let device = key(1).id();
    let expected = NetEvent::WrongDevice { device, address };
    assert_eq!(next_event(&mut events).await, expected);
    // That was all: no connection to either device.
    network.shutdown().await;
    assert_eq!(events.recv().await, None);
}

/// A QUIC server that knows nothing about rclinc gives the same answer as another version of
/// rclinc, so the address is named as well.
#[tokio::test]
async fn another_program_at_the_address_is_noticed() {
    let other = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&[9; 32]))
        .alpns(vec![b"something/else".to_vec()])
        .bind_addr("127.0.0.1:0")
        .unwrap();
    let other = other.bind().await.unwrap();
    let address = other.bound_sockets()[0];
    let accept = async {
        while let Some(incoming) = other.accept().await {
            let _ = incoming.await;
        }
    };
    let (_network, mut events) = dial(MemoryLookup::new(), address).await;
    let device = key(1).id();
    tokio::select! {
        event = next_event(&mut events) => {
            let address = Some(address);
            assert_eq!(event, NetEvent::OtherVersion { device, address });
        }
        () = accept => unreachable!("the endpoint stays open"),
    }
}

#[tokio::test]
async fn an_address_can_be_added_while_running() {
    let ((right, _right), _wrong) = targets().await;
    let config = NetConfig::loopback(MemoryLookup::new());
    let (network, mut events) = Network::start(&key(2), &config).await.unwrap();
    let device = key(1).id();
    for address in [None, Some(right.addresses()[0])] {
        network.set_peers(&Peers {
            devices: vec![PeerAddr { device, address }],
            accept_incoming: true,
        });
    }
    assert_eq!(next_event(&mut events).await, NetEvent::Connected(device));
}

// Ignored: iroh needs more than a minute to forget the wrong address.
#[tokio::test]
#[ignore = "takes more than a minute"]
async fn a_wrong_address_does_not_keep_a_device_from_being_found() {
    let lookup = MemoryLookup::new();
    let ((right, _right), (wrong, _wrong)) = targets().await;
    let device = key(1).id();
    let wrong_address = wrong.addresses()[0];
    let (_network, mut events) = dial(lookup.clone(), wrong_address).await;
    assert!(matches!(
        next_event(&mut events).await,
        NetEvent::WrongDevice { .. }
    ));
    lookup.set_endpoint_info(right.local_addr());
    let connected = timeout(Duration::from_secs(150), events.recv()).await;
    assert_eq!(connected.unwrap(), Some(NetEvent::Connected(device)));
}

#[tokio::test]
#[ignore = "takes more than a minute"]
async fn a_wrong_address_can_be_corrected() {
    let ((right, _right), (wrong, _wrong)) = targets().await;
    let (network, mut events) = dial(MemoryLookup::new(), wrong.addresses()[0]).await;
    assert!(matches!(
        next_event(&mut events).await,
        NetEvent::WrongDevice { .. }
    ));
    let device = key(1).id();
    let address = Some(right.addresses()[0]);
    network.set_peers(&Peers {
        devices: vec![PeerAddr { device, address }],
        accept_incoming: true,
    });
    let connected = timeout(Duration::from_secs(150), events.recv()).await;
    assert_eq!(connected.unwrap(), Some(NetEvent::Connected(device)));
}
