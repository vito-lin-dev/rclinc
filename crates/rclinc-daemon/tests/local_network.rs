//! Finding each other on the local network without any server.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_core::{Command, Sensitivity};
use rclinc_net::{NetConfig, RelayChoice};
use support::{Device, pair_manually};

/// No DNS, no relay, no addresses known in advance.
fn mdns_only() -> NetConfig {
    NetConfig {
        mdns: true,
        dns: false,
        relay: RelayChoice::Disabled,
        bind: None,
        known_addresses: None,
    }
}

#[tokio::test]
async fn a_daemon_starts_with_nothing_but_mdns() {
    let network = NetConfig {
        bind: Some("127.0.0.1:0".parse().unwrap()),
        ..mdns_only()
    };
    let mut device = Device::with_network(network).await;
    device.command(Command::Init { name: None }).await;
    assert_eq!(device.status().await.members, 1);
    device.stop().await;
}

// Ignored: needs a network that passes multicast, and listens on all
// interfaces, which may bring up a firewall question.
#[tokio::test]
#[ignore = "needs multicast; set RCLINC_MULTICAST=1"]
async fn devices_find_each_other_through_mdns() {
    if std::env::var("RCLINC_MULTICAST").as_deref() != Ok("1") {
        eprintln!("skipped: RCLINC_MULTICAST is not set to 1");
        return;
    }
    let mut a = Device::with_network(mdns_only()).await;
    let mut b = Device::with_network(mdns_only()).await;
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "device b").await;
    a.clipboard.copy("found you", Sensitivity::NotSensitive);
    b.wait_for_text("found you").await;
    tokio::join!(a.stop(), b.stop());
}
