//! Being told when something changes.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::time::Duration;

use rclinc_client::{
    Client, ClientError, Connection, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response,
    Subscription, Topic,
};
use rclinc_clipboard::platform::{ControlStream, control_is_private};
use rclinc_core::{ClipText, Command, Pause, Sensitivity};
use rclinc_net::MemoryLookup;
use support::{Device, MARKER, PATIENCE, pair_manually, two_devices};
use tokio::{io::AsyncReadExt, time::timeout};

/// How many clients may watch at the same time.
const MAX_SUBSCRIBERS: usize = 8;

async fn subscribe(device: &Device) -> Subscription {
    Client::new(device.path()).subscribe().await.unwrap()
}

/// Waits until `topic` is announced, whatever else is.
async fn wait_for(subscription: &mut Subscription, topic: Topic) {
    let wait = async { while subscription.next().await.unwrap() != topic {} };
    timeout(PATIENCE, wait)
        .await
        .unwrap_or_else(|_| panic!("nobody announced {topic:?}"));
}

/// Subscribes and returns what arrives as it is.
async fn subscribe_raw(device: &Device) -> ControlStream {
    let mut connection = Connection::open(device.path()).await.unwrap().unwrap();
    let request = Request::Subscribe;
    connection.send(&request, MAX_REQUEST_BYTES).await.unwrap();
    let response: Response = connection.receive(MAX_RESPONSE_BYTES).await.unwrap();
    assert_eq!(response, Response::Done);
    connection.into_stream()
}

fn push(label: &str) -> Command {
    Command::Push(ClipText::new(format!("{MARKER}{label}")))
}

#[tokio::test]
async fn every_kind_of_change_is_announced_without_its_content() {
    let lookup = MemoryLookup::new();
    let (mut a, mut b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    let mut raw = subscribe_raw(&a).await;
    let mut news = subscribe(&a).await;

    a.command(Command::Init { name: None }).await;
    wait_for(&mut news, Topic::Devices).await;
    // Adding a member is also an event, and its connection is another change.
    pair_manually(&a, &b, &format!("{MARKER}name")).await;
    wait_for(&mut news, Topic::Events).await;
    let text = format!("{MARKER}copied");
    a.clipboard.copy(&text, Sensitivity::NotSensitive);
    wait_for(&mut news, Topic::History).await;
    b.command(push("from the other device")).await;
    wait_for(&mut news, Topic::History).await;
    a.command(Command::ClearHistory).await;
    wait_for(&mut news, Topic::History).await;

    a.command(Command::Pause(Pause { until: None })).await;
    wait_for(&mut news, Topic::Sync).await;
    a.command(Command::Resume).await;
    wait_for(&mut news, Topic::Sync).await;

    a.open_pairing().await;
    wait_for(&mut news, Topic::Pairing).await;
    assert_eq!(a.request(Request::PairStop).await, Response::Done);
    wait_for(&mut news, Topic::Pairing).await;

    a.clipboard.degrade(MARKER);
    wait_for(&mut news, Topic::Clipboard).await;
    b.stop().await;
    wait_for(&mut news, Topic::Devices).await;
    a.stop().await;

    // The daemon has ended, so this is everything that was sent.
    let mut bytes = Vec::new();
    let _ = timeout(PATIENCE, raw.read_to_end(&mut bytes))
        .await
        .unwrap();
    let frames: Vec<_> = bytes.chunks(5).collect();
    assert!(frames.len() >= 10, "{frames:?}");
    for frame in frames {
        assert!(matches!(frame, [0, 0, 0, 1, 0..=5]), "{frame:?}");
    }
    let ended = timeout(PATIENCE, async { while news.next().await.is_ok() {} });
    ended.await.unwrap();
}

#[tokio::test]
async fn a_pause_that_ends_by_itself_is_announced() {
    let lookup = MemoryLookup::new();
    let mut device = Device::new(&lookup).await;
    device.command(Command::Init { name: None }).await;
    let mut news = subscribe(&device).await;
    let now = std::time::UNIX_EPOCH.elapsed().unwrap();
    let until = u64::try_from((now + Duration::from_millis(1_200)).as_millis()).unwrap();
    let until = Some(until);
    device.command(Command::Pause(Pause { until })).await;
    wait_for(&mut news, Topic::Sync).await;
    assert!(device.status().await.pause.is_some());
    wait_for(&mut news, Topic::Sync).await;
    assert_eq!(device.status().await.pause, None);
    device.stop().await;
}

#[tokio::test]
async fn clients_that_do_not_read_are_cut_off_and_disturb_nobody() {
    let (mut a, mut b) = two_devices().await;
    let client = Client::new(a.path());
    let mut news = subscribe(&a).await;
    let mut stuck = Vec::new();
    for _ in 1..MAX_SUBSCRIBERS {
        stuck.push(subscribe_raw(&a).await);
    }
    match client.subscribe().await {
        Err(ClientError::Refused(reason)) => assert!(reason.contains("too many"), "{reason}"),
        other => panic!("{other:?}"),
    }

    // Until the buffers of the system are full, and then the queue in the daemon.
    let mut rounds = 0;
    let mut another = None;
    while another.is_none() {
        for _ in 0..100 {
            // The cheapest change: it needs no file.
            client.pair_start().await.unwrap();
            wait_for(&mut news, Topic::Pairing).await;
            client.pair_stop().await.unwrap();
            wait_for(&mut news, Topic::Pairing).await;
        }
        rounds += 100;
        assert!(rounds < 10_000, "nobody was cut off");
        another = client.subscribe().await.ok();
    }
    println!("somebody was cut off after {rounds} rounds");
    let mut received = Vec::new();
    let read = stuck[0].read_to_end(&mut received);
    let _ = timeout(PATIENCE, read).await.unwrap();
    assert!(received.len() / 5 < rounds * 2);

    a.command(push("afterwards")).await;
    wait_for(&mut news, Topic::History).await;
    b.wait_for_text(&format!("{MARKER}afterwards")).await;
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_client_that_leaves_makes_room() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    let client = Client::new(device.path());
    let mut watching = Vec::new();
    for _ in 0..MAX_SUBSCRIBERS {
        watching.push(subscribe(&device).await);
    }
    assert!(client.subscribe().await.is_err());
    watching.pop();
    support::eventually(async || client.subscribe().await.is_ok()).await;
    device.stop().await;
}

#[tokio::test]
async fn invariant_s11_a_subscription_uses_the_private_channel() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    let mut news = subscribe(&device).await;
    // There is only one channel, and watching it does not open it for others.
    assert!(control_is_private(device.path()).unwrap());
    device.command(Command::Init { name: None }).await;
    wait_for(&mut news, Topic::Devices).await;
    assert!(control_is_private(device.path()).unwrap());
    device.stop().await;
    assert!(matches!(
        Client::new(device.path()).subscribe().await,
        Err(ClientError::NotRunning)
    ));
}
