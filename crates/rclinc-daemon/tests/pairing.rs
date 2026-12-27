//! Pairing complete daemons with a one-time code.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_client::{DeviceLabel, EventKind, JoinProblem};
use rclinc_core::{Command, PairingCode, Sensitivity};
use rclinc_daemon::control::{PairingReport, Request, Response};
use rclinc_net::MemoryLookup;
use support::{Device, name};

/// A device with a group and one without.
async fn member_and_stranger() -> (Device, Device) {
    let lookup = MemoryLookup::new();
    let (member, stranger) = (Device::new(&lookup).await, Device::new(&lookup).await);
    member.command(Command::Init { name: None }).await;
    (member, stranger)
}

fn wrong(code: &PairingCode) -> PairingCode {
    PairingCode::try_from(u32::from(code.clone()) ^ 1).unwrap()
}

fn assert_failed(response: Response, reason: &str) {
    match response {
        Response::Failed(text) => assert!(text.contains(reason), "{text}"),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn the_right_code_makes_a_member_that_synchronises() {
    let (mut a, mut b) = member_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    let code = a.open_pairing().await;
    assert_eq!(a.pairing().await, PairingReport::Waiting);
    assert_eq!(b.enter_code(code, a_id).await, Response::Paired(a_id));
    assert!(matches!(
        a.pairing().await,
        PairingReport::Paired { device, .. } if device == b_id
    ));
    b.wait_for_status(|status| status.online == 1).await;

    a.clipboard.copy("from a", Sensitivity::NotSensitive);
    b.wait_for_text("from a").await;
    b.clipboard.copy("from b", Sensitivity::NotSensitive);
    a.wait_for_text("from b").await;

    // Nobody was mistaken for a stranger on the way, although both sides start
    // dialing at slightly different times.
    for device in [&a, &b] {
        let events = device.events().await;
        assert!(events.iter().all(|event| !event.warning), "{events:?}");
    }
    let events = a.events().await;
    let joined = format!("device {b_id}");
    let count = events.iter().filter(|e| e.text.contains(&joined)).count();
    assert_eq!(count, 1);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn invariant_s9_a_wrong_code_is_reported_and_voids_the_code() {
    let (mut a, mut b) = member_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    let code = a.open_pairing().await;
    let response = b.enter_code(wrong(&code), a_id).await;
    assert_failed(response, "the code was wrong");
    support::eventually(async || matches!(a.pairing().await, PairingReport::Failed(_))).await;
    let events = a.events().await;
    let failure = format!("pairing with {b_id} failed");
    let reported = events
        .iter()
        .any(|e| e.warning && e.text.contains(&failure));
    assert!(reported, "{events:?}");
    let notices = a.notifier.notices();
    let told = notices
        .iter()
        .any(|notice| notice.title == "Pairing failed");
    assert!(told, "{notices:?}");

    let response = b.enter_code(code, a_id).await;
    assert_failed(response, "no open pairing window");
    assert_eq!(a.status().await.members, 1);
    assert_eq!(b.status().await.members, 0);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_cancelled_code_is_void() {
    let (mut a, mut b) = member_and_stranger().await;
    let code = a.open_pairing().await;
    assert_eq!(a.request(Request::PairStop).await, Response::Done);
    assert_eq!(a.pairing().await, PairingReport::Expired);
    let response = b.enter_code(code, a.id().await).await;
    assert_failed(response, "no open pairing window");
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_revoked_device_cannot_come_back_with_a_code() {
    let (mut a, mut b) = member_and_stranger().await;
    let device = b.id().await;
    let add = Command::AddMember {
        device: device.into(),
        name: name("b"),
    };
    a.command(add).await;
    let cascade = false;
    a.command(Command::Revoke { device, cascade }).await;
    let code = a.open_pairing().await;
    let response = b.enter_code(code, a.id().await).await;
    assert_failed(response, "may have been revoked");
    assert_eq!(a.status().await.members, 1);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn pairing_needs_a_member_on_one_side_and_a_stranger_on_the_other() {
    let (mut a, mut b) = member_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    let response = b.request(Request::PairStart).await;
    assert_failed(response, "does not belong to a group");
    let code = a.open_pairing().await;
    let response = a.enter_code(code.clone(), b_id).await;
    assert_failed(response.clone(), "already belongs to a group");
    // Groups cannot be merged, so this is what helps.
    assert_failed(response, "run `rclinc reset` first");
    let response = b.enter_code(code, b_id).await;
    assert_failed(response, "the id of this device");
    assert_eq!(a.id().await, a_id);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn the_sponsor_tells_the_name_that_the_group_knows() {
    let (mut a, mut b) = member_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    // As after an attempt that broke off at the very end.
    let device = b_id.into();
    let known = name("first name");
    a.command(Command::AddMember {
        device,
        name: known.clone(),
    })
    .await;
    let code = a.open_pairing().await;
    let (peer, name) = (Some(a_id.into()), Some(name("second name")));
    let response = b.request(Request::PairJoin { code, peer, name }).await;
    assert_eq!(response, Response::Paired(a_id));
    let (device, name) = (b_id, known);
    assert_eq!(a.pairing().await, PairingReport::Paired { device, name });
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn programs_can_ask_why_joining_failed_and_what_has_happened() {
    let (mut a, mut b) = member_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    let problem = async |device: &Device| match device.request(Request::JoinProblem).await {
        Response::JoinProblem(problem) => problem,
        other => panic!("{other:?}"),
    };
    assert_eq!(problem(&b).await, None);

    let code = a.open_pairing().await;
    let response = b.enter_code(wrong(&code), a_id).await;
    assert!(matches!(response, Response::Failed(_)));
    assert_eq!(problem(&b).await, Some(JoinProblem::WrongCode));
    let response = b.enter_code(code, a_id).await;
    assert!(matches!(response, Response::Failed(_)));
    assert_eq!(problem(&b).await, Some(JoinProblem::NotOpen));
    let code = a.open_pairing().await;
    assert!(matches!(
        a.enter_code(code.clone(), b_id).await,
        Response::Failed(_)
    ));
    assert_eq!(problem(&a).await, Some(JoinProblem::NotPossible));

    assert_eq!(b.enter_code(code, a_id).await, Response::Paired(a_id));
    assert_eq!(problem(&b).await, None);

    let Response::Events(events) = a.request(Request::Events).await else {
        panic!("no events");
    };
    let numbers: Vec<_> = events.iter().map(|event| event.number).collect();
    assert_eq!(numbers, (0..events.len() as u64).collect::<Vec<_>>());
    let label = |id, name| DeviceLabel { id, name };
    let failed = EventKind::PairingFailed {
        device: label(b_id, None),
        wrong_code: true,
    };
    let a_name = a.status().await.name;
    let b_name = b.status().await.name;
    let joined = EventKind::DeviceJoined {
        device: label(b_id, Some(b_name)),
        introducer: label(a_id, Some(a_name)),
        introducer_revoked: false,
    };
    for kind in [failed, joined] {
        assert!(events.iter().any(|event| event.kind == kind), "{events:#?}");
    }
    tokio::join!(a.stop(), b.stop());
}
