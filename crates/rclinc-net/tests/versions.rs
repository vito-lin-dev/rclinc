//! Devices that know both versions of the sync protocol, and devices like those with rclinc
//! 0.1, which only know the first one.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use iroh::{Endpoint, SecretKey, endpoint::presets};
use rclinc_core::{
    ClipText, Command, DeviceId, Engine, Event, Image, ImageData, Input, Message, SYNC_ALPN,
    Sensitivity, codec::HEADER_BYTES, v2,
};
use rclinc_net::{Events, MemoryLookup, NetConfig, NetEvent, Network, Peers};
use support::{Node, PATIENCE, join, key, name, synced};
use tokio::time::timeout;

const NEW: bool = true;
const OLD: bool = false;

fn config(is_new: bool, lookup: &MemoryLookup) -> NetConfig {
    NetConfig {
        only_first_version: !is_new,
        ..NetConfig::loopback(lookup.clone())
    }
}

async fn node(n: u8, is_new: bool, lookup: &MemoryLookup) -> Node {
    let config = config(is_new, lookup);
    let (network, events) = Network::start(&key(n), &config).await.unwrap();
    lookup.set_endpoint_info(network.local_addr());
    let mut node = Node::with_network(n, network, events);
    node.engine.set_images(is_new);
    node
}

/// Two networks of which only the first dials.
async fn dial(dialer: bool, target: bool) -> [(Network, Events); 2] {
    let start = async |n: u8, is_new: bool| {
        let config = config(is_new, &MemoryLookup::new());
        Network::start(&key(n), &config).await.unwrap()
    };
    let (from, to) = tokio::join!(start(1, dialer), start(2, target));
    // It has no address of the other one, so it cannot dial.
    to.0.set_peers(&Peers {
        devices: vec![key(1).id().into()],
        accept_incoming: true,
    });
    let address = Some(to.0.addresses()[0]);
    let device = key(2).id();
    from.0.set_peers(&Peers {
        devices: vec![rclinc_core::PeerAddr { device, address }],
        accept_incoming: false,
    });
    [from, to]
}

async fn next_event(events: &mut Events) -> NetEvent {
    timeout(PATIENCE, events.recv()).await.unwrap().unwrap()
}

#[tokio::test]
async fn two_devices_use_the_newest_version_both_know() {
    let try_out = async |dialer, target| {
        let mut nodes = dial(dialer, target).await;
        for (n, (network, events)) in nodes.iter_mut().enumerate() {
            let peer = key(if n == 0 { 2 } else { 1 }).id();
            assert_eq!(next_event(events).await, NetEvent::Connected(peer));
            let expected = dialer && target;
            assert_eq!(
                network.is_second_version(peer),
                expected,
                "{dialer} {target}"
            );
        }
        // The connection carries messages of its version.
        let [(from, from_events), (_, to_events)] = &mut nodes;
        let ts = rclinc_core::LamportTs {
            counter: 1,
            device: key(1).id(),
        };
        let first = Message::ClearHistory { up_to: ts };
        let second = v2::Message::ClearHistory { up_to: ts };
        let expected = if dialer && target {
            NetEvent::MessageV2(key(1).id(), second.clone())
        } else {
            NetEvent::Message(key(1).id(), first.clone())
        };
        // Once it knows the way, the other side may replace the connection with its own.
        let arrived = async {
            loop {
                match to_events.recv().await.unwrap() {
                    NetEvent::Connected(_)
                    | NetEvent::Disconnected(_)
                    | NetEvent::PathChanged(..) => {}
                    event => break event,
                }
            }
        };
        let sending = async {
            loop {
                // Only one of them fits, and the other one is dropped.
                from.send(key(2).id(), first.clone());
                from.send_v2(key(2).id(), second.clone());
                from_events.recv().await.unwrap();
            }
        };
        let event = timeout(PATIENCE, async {
            tokio::select! {
                event = arrived => event,
                () = sending => unreachable!("it goes on forever"),
            }
        });
        assert_eq!(event.await.unwrap(), expected);
        for (network, events) in nodes {
            drop(events);
            network.shutdown().await;
        }
    };
    tokio::join!(
        try_out(NEW, NEW),
        try_out(NEW, OLD),
        try_out(OLD, NEW),
        try_out(OLD, OLD),
    );
}

/// Runs all nodes until `done`, failing the test if that takes too long.
async fn drive(nodes: &mut [Node; 3], done: impl Fn(&[Node; 3]) -> bool) {
    let work = async {
        while !done(nodes) {
            let [a, b, c] = nodes;
            tokio::select! {
                () = a.next() => {}
                () = b.next() => {}
                () = c.next() => {}
            }
        }
    };
    timeout(PATIENCE, work).await.unwrap();
}

/// What a device knows, in words.
fn history(engine: &Engine) -> Vec<String> {
    let items = engine.history().items().iter();
    let words = items.map(|item| match &item.content {
        v2::Content::Text(text) => text.as_str().to_owned(),
        v2::Content::Image(image) => format!("{}x{}", image.width, image.height),
    });
    words.collect()
}

fn copy_image(node: &mut Node, width: u32) {
    let image = Image::png(width, 10, ImageData::new(vec![1, 2, 3]));
    let actions = node.engine.handle(Input::ImageCopied {
        image,
        sensitivity: Sensitivity::NotSensitive,
    });
    node.run(actions);
}

#[tokio::test]
async fn two_new_devices_and_an_old_one_share_what_each_can() {
    let lookup = MemoryLookup::new();
    let (mut a, mut b, mut c) = tokio::join!(
        node(1, NEW, &lookup),
        node(2, NEW, &lookup),
        node(3, OLD, &lookup),
    );
    join(&mut a, &mut b).await;
    a.command(Command::AddMember {
        device: key(3).id().into(),
        name: name(3),
    });
    c.command(Command::Join(key(1).id().into()));
    let mut nodes = [a, b, c];
    drive(&mut nodes, |[a, b, c]| {
        synced(a, b) && synced(a, c) && synced(b, c)
    })
    .await;
    assert!(nodes[0].network.is_second_version(key(2).id()));
    for n in [0, 1] {
        assert!(!nodes[n].network.is_second_version(key(3).id()));
    }

    copy_image(&mut nodes[0], 40);
    nodes[0].command(Command::Push(ClipText::new("after the image")));
    let both = ["after the image", "40x10"];
    drive(&mut nodes, |[a, b, c]| {
        history(&a.engine) == both
            && history(&b.engine) == both
            && history(&c.engine) == ["after the image"]
    })
    .await;
    nodes[2].command(Command::Push(ClipText::new("from the old one")));
    drive(&mut nodes, |nodes| {
        let newest = |node: &Node| history(&node.engine)[0] == "from the old one";
        nodes.iter().all(newest)
    })
    .await;

    nodes[2].command(Command::ClearHistory);
    drive(&mut nodes, |nodes| {
        nodes.iter().all(|node| history(&node.engine).is_empty())
    })
    .await;

    nodes[1].command(Command::Push(ClipText::new("kept")));
    let copied = |nodes: &[Node; 3]| nodes.iter().all(|node| !history(&node.engine).is_empty());
    drive(&mut nodes, copied).await;
    copy_image(&mut nodes[0], 50);
    drive(&mut nodes, |[_, b, _]| history(&b.engine)[0] == "50x10").await;
    // The old one throws out the device that the image is from.
    nodes[2].command(Command::Revoke {
        device: key(1).id(),
        cascade: false,
    });
    drive(&mut nodes, |[a, b, c]| {
        let knows = |node: &Node| node.engine.membership().is_revoked(&key(1).id());
        knows(a) && knows(b) && history(&b.engine) == ["kept"] && history(&c.engine) == ["kept"]
    })
    .await;
    // Nobody has seen anything strange.
    for node in &nodes {
        let is_strange = |event: &&Event| {
            matches!(
                event,
                Event::ProtocolViolation { .. } | Event::ItemDropped { .. }
            )
        };
        assert_eq!(node.log.iter().find(is_strange), None);
    }
}

/// A connection of the first version gets the greeting of rclinc 0.1.1, byte for byte.
#[tokio::test]
async fn invariant_s30_the_greeting_has_not_changed() {
    let member: DeviceId = key(2).id();
    let mut node = node(1, NEW, &MemoryLookup::new()).await;
    node.command(Command::Init { name: None });
    copy_image(&mut node, 40);
    node.command(Command::Push(ClipText::new("text")));
    node.command(Command::AddMember {
        device: member.into(),
        name: name(2),
    });

    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&key(2).to_bytes()))
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let address = node.network.local_addr();
    let greeting = async {
        let connection = endpoint.connect(address, SYNC_ALPN).await.unwrap();
        let (mut send, mut receive) = connection.open_bi().await.unwrap();
        // The other side only hears of the stream when something is sent.
        send.write_all(&[0]).await.unwrap();
        let mut header = [0; HEADER_BYTES];
        receive.read_exact(&mut header).await.unwrap();
        let length = usize::try_from(u32::from_be_bytes(header)).unwrap();
        let mut payload = vec![0; length];
        receive.read_exact(&mut payload).await.unwrap();
        payload
    };
    let greeting = timeout(PATIENCE, async {
        tokio::select! {
            greeting = greeting => greeting,
            () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
        }
    });
    let greeting = greeting.await.unwrap();

    let device = node.engine.id();
    let membership = node.engine.membership().digest();
    let text = &node.engine.history().items()[0];
    assert_eq!(text.as_text().unwrap().as_str(), "text");
    let mut expected = vec![0, 1, 8];
    expected.extend(b"device 1");
    let counter = u8::try_from(node.engine.persistent_state().counter).unwrap();
    // The clock, no clear mark, and one item of the two: the text.
    expected.extend([counter, 0, 1, u8::try_from(text.ts.counter).unwrap()]);
    expected.extend(device.as_bytes());
    expected.extend(membership);
    assert_eq!(greeting, expected);
}
