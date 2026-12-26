//! Finding each other on the local network without any server.
//!
//! The announcements are real multicasts. The connections stay on loopback,
//! because the firewall of macOS blocks everything else for programs that the
//! user has not approved.
//!
//! The tests that need multicast to work are ignored by default:
//!
//! ```text
//! RCLINC_MULTICAST=1 cargo test -p rclinc-daemon --test local_network -- --ignored
//! ```
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_core::{Command, Sensitivity};
use rclinc_daemon::control::{Request, Response};
use rclinc_net::{NetConfig, RelayChoice};
use support::{Device, pair_manually};

fn multicast_allowed() -> bool {
    let allowed = std::env::var("RCLINC_MULTICAST").as_deref() == Ok("1");
    if !allowed {
        eprintln!("skipped: RCLINC_MULTICAST is not set to 1");
    }
    allowed
}

/// No DNS, no relay, no addresses known in advance.
async fn device() -> Device {
    Device::with_network(NetConfig {
        mdns: true,
        dns: false,
        relay: RelayChoice::Disabled,
        bind: Some("127.0.0.1:0".parse().unwrap()),
        known_addresses: None,
    })
    .await
}

#[tokio::test]
async fn a_daemon_starts_with_nothing_but_mdns() {
    let mut device = device().await;
    device.command(Command::Init { name: None }).await;
    assert_eq!(device.status().await.members, 1);
    device.stop().await;
}

// Ignored: needs a network interface that passes multicast.
#[tokio::test]
#[ignore = "needs multicast; set RCLINC_MULTICAST=1"]
async fn devices_find_each_other_through_mdns() {
    if !multicast_allowed() {
        return;
    }
    let (mut a, mut b) = tokio::join!(device(), device());
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "device b").await;
    a.clipboard.copy("found you", Sensitivity::NotSensitive);
    b.wait_for_text("found you").await;
    tokio::join!(a.stop(), b.stop());
}

// Ignored: needs a network interface that passes multicast.
#[tokio::test]
#[ignore = "needs multicast; set RCLINC_MULTICAST=1"]
async fn a_code_is_enough_to_find_the_right_device() {
    if !multicast_allowed() {
        return;
    }
    // One device without an open window is in the way.
    let (mut a, mut b, mut other) = tokio::join!(device(), device(), device());
    a.command(Command::Init { name: None }).await;
    other.command(Command::Init { name: None }).await;
    let code = a.open_pairing().await;
    let peer = None;
    let name = None;
    let response = b.request(Request::PairJoin { code, peer, name }).await;
    assert_eq!(response, Response::Paired(a.id().await));
    b.wait_for_status(|status| status.online == 1).await;
    tokio::join!(a.stop(), b.stop(), other.stop());
}
