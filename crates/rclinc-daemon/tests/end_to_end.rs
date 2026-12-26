//! Two daemons, from pairing to synchronised clipboards.

mod support;

use rclinc_core::{ClipText, Command, ContentHash, Direction, Pause, Selection, Sensitivity};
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
    assert!(!find("device a").path.as_ref().unwrap().relayed);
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

const FOREVER: Command = Command::Pause(Pause { until: None });

#[tokio::test]
async fn invariant_s17_what_was_copied_during_a_pause_is_not_sent_after_it() {
    let (mut a, mut b) = two_devices().await;
    a.command(FOREVER).await;
    a.clipboard.copy("noticed", Sensitivity::NotSensitive);
    a.wait_for_status(|status| status.ignored == 1).await;
    // The report of this one is still under way when the pause ends.
    a.clipboard
        .copy_unnoticed("private", Sensitivity::NotSensitive);
    a.command(Command::Resume).await;
    let status = a.status().await;
    assert_eq!((status.pause, status.ignored, status.history), (None, 2, 0));

    a.clipboard.copy("afterwards", Sensitivity::NotSensitive);
    b.wait_for_text("afterwards").await;
    for device in [&a, &b] {
        assert_eq!(device.texts().await, ["afterwards"]);
    }
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_paused_daemon_stays_paused_after_a_restart() {
    let (mut a, mut b) = two_devices().await;
    b.command(FOREVER).await;
    b.stop().await;
    b.start().await;
    assert_eq!(b.status().await.pause, Some(Pause { until: None }));
    a.clipboard.copy("text", Sensitivity::NotSensitive);
    b.wait_for_status(|status| status.history == 1).await;
    assert_eq!(b.clipboard.writes(), []);

    let push = Request::Command(Command::Push(ClipText::new("pushed")));
    let refused = b.request(push).await;
    assert!(matches!(refused, Response::Failed(why) if why.contains("rclinc resume")));

    // Resuming does not bring back what came in during the pause.
    b.command(Command::Resume).await;
    a.clipboard.copy("next", Sensitivity::NotSensitive);
    b.wait_for_text("next").await;
    assert_eq!(b.clipboard.writes(), [ClipText::new("next")]);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_pause_ends_at_its_time() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    let pause = |until| Command::Pause(Pause { until: Some(until) });
    device.command(pause(u64::MAX)).await;
    let status = device.status().await;
    assert_eq!(
        status.pause,
        Some(Pause {
            until: Some(u64::MAX)
        })
    );
    // Long ago.
    device.command(pause(1)).await;
    device
        .wait_for_status(|status| status.pause.is_none())
        .await;

    // The same if nobody was there to notice.
    device.stop().await;
    {
        let data_dir = DataDir::open(device.path()).unwrap().unwrap();
        let key = data_dir.load_or_create_key().unwrap();
        let mut state = data_dir.load_state(&key).unwrap();
        assert_eq!(state.pause, None);
        state.pause = Some(Pause { until: Some(1) });
        data_dir.save_state(&state).unwrap();
    }
    device.start().await;
    device
        .wait_for_status(|status| status.pause.is_none())
        .await;
    device.stop().await;
}

#[tokio::test]
async fn the_direction_reaches_the_engine() {
    let (mut a, mut b) = two_devices().await;
    for (device, direction) in [
        (&mut a, Direction::SendOnly),
        (&mut b, Direction::ReceiveOnly),
    ] {
        device.stop().await;
        device.direction = direction;
        device.start().await;
        assert_eq!(device.status().await.direction, direction);
    }
    b.clipboard.copy("stays", Sensitivity::NotSensitive);
    b.wait_for_status(|status| status.ignored == 1).await;
    a.clipboard.copy("travels", Sensitivity::NotSensitive);
    b.wait_for_text("travels").await;
    assert_eq!(a.texts().await, ["travels"]);
    tokio::join!(a.stop(), b.stop());
}
