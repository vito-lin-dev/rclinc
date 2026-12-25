//! Two daemons, from pairing to synchronised clipboards.

mod support;

use rclinc_core::{ClipText, Command, ContentHash, Selection, Sensitivity};
use rclinc_daemon::{
    DataDir,
    control::{GroupReport, Request, Response, request},
};
use rclinc_net::MemoryLookup;
use support::{Device, two_devices};

#[tokio::test]
async fn a_copied_text_appears_in_the_other_clipboard() {
    let (mut a, mut b) = two_devices().await;
    a.clipboard.copy("from a", Sensitivity::NotSensitive);
    b.wait_for_text("from a").await;
    b.clipboard.copy("from b", Sensitivity::NotSensitive);
    a.wait_for_text("from b").await;
    assert_eq!(a.texts().await, ["from b", "from a"]);
    assert_eq!(b.texts().await, ["from b", "from a"]);
    // Neither side echoed what it received.
    assert_eq!(a.clipboard.writes().len(), 1);
    assert_eq!(b.clipboard.writes().len(), 1);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_restarted_daemon_fetches_the_history() {
    let (mut a, mut b) = two_devices().await;
    for text in ["one", "two", "three"] {
        a.clipboard.copy(text, Sensitivity::NotSensitive);
    }
    b.wait_for_text("three").await;
    b.stop().await;
    b.start().await;
    b.wait_for_status(|status| status.history == 3).await;
    assert_eq!(b.texts().await, ["three", "two", "one"]);
    assert_eq!(b.status().await.group, GroupReport::Member);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn reports_describe_the_group() {
    let (mut a, mut b) = two_devices().await;
    let peers = b.peers().await;
    let find = |name: &str| peers.iter().find(|p| p.name.as_str() == name).unwrap();
    assert_eq!(find("device a").online, Some(true));
    assert!(!find("device a").path.unwrap().relayed);
    assert_eq!(find("device b").path, None);
    assert_eq!(find("device b").online, None);
    assert_eq!(find("device b").introducer, a.id().await);

    a.clipboard
        .copy("no text without --show", Sensitivity::Unknown);
    b.wait_for_text("no text without --show").await;
    let Response::History(history) = b.request(Request::History { show: false }).await else {
        panic!("no history");
    };
    assert_eq!(history[0].text, None);
    assert_eq!(history[0].origin, "device a");
    assert_eq!(history[0].length, 22);
    assert_eq!(a.status().await.unknown_sensitivity, 1);

    // Everyone notices the new member and who let it in.
    let introducer = a.id().await.to_string();
    let joined = |text: &str| text.contains("(device b) joined") && text.contains(&introducer);
    assert!(a.events().await.iter().any(|event| joined(&event.text)));
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn clearing_and_revoking_reach_the_other_device() {
    let (mut a, mut b) = two_devices().await;
    a.clipboard.copy("text", Sensitivity::NotSensitive);
    b.wait_for_text("text").await;
    b.command(Command::ClearHistory).await;
    a.wait_for_status(|status| status.history == 0).await;

    let revoke = Command::Revoke {
        device: b.id().await,
        cascade: false,
    };
    a.command(revoke).await;
    b.wait_for_status(|status| status.group == GroupReport::Revoked)
        .await;
    assert_eq!(a.peers().await.len(), 1);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn failed_commands_explain_themselves() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    let response = device
        .request(Request::Command(Command::ClearHistory))
        .await;
    assert!(matches!(response, Response::Failed(reason) if reason.contains("rclinc init")));
    device.stop().await;
}

#[tokio::test]
async fn the_channel_and_the_lock_are_released_on_stop() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    assert!(DataDir::open(device.path()).unwrap().is_err());
    device.stop().await;
    assert_eq!(request(device.path(), &Request::Id).await.unwrap(), None);
    assert!(DataDir::open(device.path()).unwrap().is_ok());
}

#[tokio::test]
async fn an_older_text_can_be_copied_again() {
    let (mut a, mut b) = two_devices().await;
    for text in ["one", "two", "three"] {
        a.clipboard.copy(text, Sensitivity::NotSensitive);
    }
    b.wait_for_text("three").await;
    let copy = Request::Command(Command::Copy(Selection::Number(3)));
    let expected = Response::Copied {
        length: 3,
        hash: ContentHash::of("one").short(),
    };
    assert_eq!(a.request(copy).await, expected);
    assert_eq!(a.clipboard.content(), Some(ClipText::new("one")));
    b.wait_for_text("one").await;
    for device in [&a, &b] {
        assert_eq!(device.texts().await, ["one", "three", "two"]);
    }
    tokio::join!(a.stop(), b.stop());
}
