//! Joining with what a phone has scanned, without any other way to find a device.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{fs, net::SocketAddr};

use rclinc_client::{GroupReport, JoinProblem};
use rclinc_core::{Command, Invitation, Sensitivity};
use rclinc_daemon::control::{Request, Response};
use rclinc_net::MemoryLookup;
use support::Device;

/// Two devices that do not know where the other one is, and only the first has a group.
async fn strangers() -> (Device, Device) {
    let (a, b) = (MemoryLookup::new(), MemoryLookup::new());
    let (a, b) = tokio::join!(Device::new(&a), Device::new(&b));
    a.command(Command::Init { name: None }).await;
    (a, b)
}

/// What the page of `device` would show as a QR code.
async fn shown_by(device: &Device) -> Invitation {
    let code = device.open_pairing().await;
    match device.request(Request::Addresses).await {
        Response::Addresses { device, addresses } => Invitation::new(device, code, &addresses),
        other => panic!("{other:?}"),
    }
}

async fn accept(device: &Device, invitation: &Invitation) -> Response {
    // As if it was scanned.
    let invitation = invitation.to_string().parse().unwrap();
    let name = None;
    device.request(Request::Accept { invitation, name }).await
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[tokio::test]
async fn a_scanned_code_is_enough_to_pair_and_to_synchronise() {
    let (mut a, mut b) = strangers().await;
    let invitation = shown_by(&a).await;
    assert!(!invitation.addresses().is_empty());
    assert_eq!(
        accept(&b, &invitation).await,
        Response::Paired(a.id().await)
    );
    b.wait_for_status(|status| status.online == 1).await;
    a.clipboard.copy("from a", Sensitivity::NotSensitive);
    b.wait_for_text("from a").await;
    b.clipboard.copy("from b", Sensitivity::NotSensitive);
    a.wait_for_text("from b").await;
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn invariant_s36_scanned_addresses_are_not_kept() {
    let (mut a, mut b) = strangers().await;
    let invitation = shown_by(&a).await;
    accept(&b, &invitation).await;
    b.wait_for_status(|status| status.online == 1).await;
    let a_id = a.id().await;
    let known = async |device: &Device| {
        let mut peers = device.peers().await.into_iter();
        peers.find(|peer| peer.id == a_id).unwrap().address
    };
    assert_eq!(known(&b).await, None);
    b.stop().await;
    for file in fs::read_dir(b.path()).unwrap() {
        let path = file.unwrap().path();
        let bytes = if path.is_file() {
            fs::read(&path).unwrap()
        } else {
            Vec::new()
        };
        for address in invitation.addresses() {
            let port = address.port().to_string();
            assert!(
                !contains(&bytes, address.to_string().as_bytes()),
                "{path:?}"
            );
            assert!(!contains(&bytes, format!(":{port}").as_bytes()), "{path:?}");
        }
    }
    b.start().await;
    assert_eq!(known(&b).await, None);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_used_or_wrong_invitation_changes_nothing() {
    let (mut a, mut b) = strangers().await;
    let first = shown_by(&a).await;
    let second = shown_by(&a).await;
    let problem = async || match b.request(Request::JoinProblem).await {
        Response::JoinProblem(problem) => problem,
        other => panic!("{other:?}"),
    };
    // Only the newest code is valid, and a wrong one voids that as well (S9).
    if first.code() != second.code() {
        assert!(matches!(accept(&b, &first).await, Response::Failed(_)));
        assert_eq!(problem().await, Some(JoinProblem::WrongCode));
        assert!(matches!(accept(&b, &second).await, Response::Failed(_)));
        assert_eq!(problem().await, Some(JoinProblem::NotOpen));
    }
    // Somebody else answers at this address.
    let own = shown_by(&a).await;
    let nobody: [SocketAddr; 1] = own.addresses()[..1].try_into().unwrap();
    let other = Invitation::new(rclinc_net::generate_key().id(), own.code().clone(), &nobody);
    assert!(matches!(accept(&b, &other).await, Response::Failed(_)));
    assert_eq!(problem().await, Some(JoinProblem::WrongDevice));
    assert_eq!(b.status().await.group, GroupReport::None);
    assert_eq!(a.status().await.members, 1);
    tokio::join!(a.stop(), b.stop());
}
