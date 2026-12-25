//! Synchronising when nothing but a relay connects two devices.
//!
//! This is a unit test because the endpoints need two settings that the crate
//! deliberately does not offer: no direct connections, and trust in the made-up
//! certificate of the test relay. The relay runs in this process on loopback.

#[path = "../tests/support/mod.rs"]
mod support;

use iroh::{EndpointAddr, test_utils::run_relay_server, tls::CaTlsConfig};
use rclinc_core::{ClipText, Command};
use support::{Node, drive, join, key};

use crate::{MemoryLookup, NetConfig, Network, PathKind, RelayChoice};

#[tokio::test]
async fn devices_synchronise_through_a_relay() {
    let (_, url, relay) = run_relay_server().await.unwrap();
    assert!(relay.https_addr().unwrap().ip().is_loopback());

    let lookup = MemoryLookup::new();
    let config = NetConfig {
        relay: RelayChoice::Custom(vec![url.clone()]),
        ..NetConfig::loopback(lookup.clone())
    };
    let start = async |n: u8| {
        let endpoint = config.endpoint(&key(n)).unwrap();
        let endpoint = endpoint
            .clear_ip_transports()
            .ca_tls_config(CaTlsConfig::insecure_skip_verify());
        let started = Network::start_endpoint(&key(n), endpoint, false).await;
        let (network, events) = started.unwrap();
        let id = network.local_addr().id;
        lookup.set_endpoint_info(EndpointAddr::new(id).with_relay_url(url.clone()));
        Node::with_network(n, network, events)
    };
    let (mut a, mut b) = (start(1).await, start(2).await);

    join(&mut a, &mut b).await;
    for (node, peer) in [(&a, &b), (&b, &a)] {
        let path = node.network.path(peer.engine.id()).unwrap();
        assert_eq!(path.kind, PathKind::Relay);
    }
    a.command(Command::Push(ClipText::new("through the relay")));
    drive(&mut a, &mut b, |_, b| b.clipboard == ["through the relay"]).await;

    drop((a.events, b.events));
    tokio::join!(a.network.shutdown(), b.network.shutdown());
}
