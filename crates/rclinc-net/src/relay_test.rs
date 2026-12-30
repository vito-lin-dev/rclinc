//! Synchronising when nothing but a relay connects two devices.
//!
//! This is a unit test because the endpoints need two settings that the crate
//! deliberately does not offer: no direct connections, and trust in the made-up
//! certificate of the test relay. The relay runs in this process on loopback.

#[path = "../tests/support/mod.rs"]
mod support;

use iroh::{EndpointAddr, RelayUrl, test_utils::run_relay_server, tls::CaTlsConfig};
use rclinc_core::{
    ClipText, Command, Image, ImageData, Input, MAX_RELAYED_BYTES, Selection, Sensitivity,
};
use support::{Node, PATIENCE, drive, join, key, name};
use tokio::time::timeout;

use crate::{MemoryLookup, NetConfig, NetEvent, Network, PathKind, RelayChoice};

/// Starts devices that can use nothing but the relay at `url`.
async fn start(n: u8, url: &RelayUrl, lookup: Option<&MemoryLookup>) -> Node {
    let config = NetConfig {
        relay: RelayChoice::Custom(vec![url.clone()]),
        known_addresses: lookup.cloned(),
        ..NetConfig::loopback(MemoryLookup::new())
    };
    let endpoint = config.endpoint(&key(n)).unwrap();
    let endpoint = endpoint
        .clear_ip_transports()
        .ca_tls_config(CaTlsConfig::insecure_skip_verify());
    let started = Network::start_endpoint(&key(n), &config, endpoint).await;
    let (network, events) = started.unwrap();
    if let Some(lookup) = lookup {
        let id = network.local_addr().id;
        lookup.set_endpoint_info(EndpointAddr::new(id).with_relay_url(url.clone()));
    }
    Node::with_network(n, network, events)
}

async fn synchronise(mut a: Node, mut b: Node, url: &RelayUrl) {
    join(&mut a, &mut b).await;
    for (node, peer) in [(&a, &b), (&b, &a)] {
        let path = node.network.path(peer.engine.id()).unwrap();
        assert_eq!(path.kind, PathKind::Relay);
        assert_eq!(Some(path.remote.as_str()), url.host_str());
    }
    a.command(Command::Push(ClipText::new("through the relay")));
    drive(&mut a, &mut b, |_, b| b.clipboard == ["through the relay"]).await;

    drop((a.events, b.events));
    tokio::join!(a.network.shutdown(), b.network.shutdown());
}

#[tokio::test]
async fn devices_synchronise_through_a_relay() {
    let (_, url, relay) = run_relay_server().await.unwrap();
    assert!(relay.https_addr().unwrap().ip().is_loopback());
    let lookup = MemoryLookup::new();
    let a = start(1, &url, Some(&lookup)).await;
    let b = start(2, &url, Some(&lookup)).await;
    synchronise(a, b, &url).await;
}

/// No mDNS, no DNS, no addresses: only the ids and the relay all members share.
#[tokio::test]
async fn a_shared_relay_is_enough_to_find_each_other() {
    let (_, url, _relay) = run_relay_server().await.unwrap();
    let (a, b) = (start(1, &url, None).await, start(2, &url, None).await);
    synchronise(a, b, &url).await;
}

#[tokio::test]
async fn a_code_can_be_entered_through_a_shared_relay() {
    let (_, url, _relay) = run_relay_server().await.unwrap();
    let mut a = start(1, &url, None).await;
    let b = start(2, &url, None).await;
    let code = a.network.open_pairing();
    let join = b
        .network
        .join_with_code(name(2), code, Some(key(1).id().into()));
    let admit = async {
        let event = a.events.recv().await;
        assert!(matches!(event, Some(NetEvent::Paired { .. })), "{event:?}");
        a.network.admit(key(2).id(), true);
    };
    let (joined, ()) = timeout(PATIENCE, async { tokio::join!(join, admit) })
        .await
        .unwrap();
    assert_eq!(joined, Ok(key(1).id()));
}

/// Public relays limit how much passes through, so a large image has to be asked for.
#[tokio::test]
async fn only_small_images_go_through_a_relay_on_their_own() {
    let (_, url, _relay) = run_relay_server().await.unwrap();
    let lookup = MemoryLookup::new();
    let mut a = start(1, &url, Some(&lookup)).await;
    let mut b = start(2, &url, Some(&lookup)).await;
    a.engine.set_images(true);
    b.engine.set_images(true);
    join(&mut a, &mut b).await;
    let large = usize::try_from(MAX_RELAYED_BYTES).unwrap() + 1;
    let mut hash = None;
    for (width, bytes) in [(1, large), (2, 1000)] {
        let image = Image::png(width, 1, ImageData::new(vec![1; bytes]));
        hash = hash.or(Some(image.hash()));
        let sensitivity = Sensitivity::NotSensitive;
        let actions = a.engine.handle(Input::ImageCopied { image, sensitivity });
        a.run(actions);
        let items = usize::try_from(width).unwrap();
        drive(&mut a, &mut b, |_, b| {
            b.engine.history().items().len() == items
        })
        .await;
    }
    drive(&mut a, &mut b, |_, b| !b.clipboard.is_empty()).await;
    assert_eq!(b.clipboard, ["image 2x1"]);
    let prefix = hash.unwrap().short().parse().unwrap();
    b.command(Command::Copy(Selection::Hash(prefix)));
    drive(&mut a, &mut b, |_, b| b.clipboard.len() == 2).await;
    assert_eq!(b.clipboard, ["image 2x1", "image 1x1"]);
}
