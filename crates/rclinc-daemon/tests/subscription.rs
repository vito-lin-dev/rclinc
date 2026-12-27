//! Being told when something changes.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{cell::Cell, time::Duration};

use rclinc_client::{
    Client, ClientError, Connection, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response,
    Subscription, Topic,
};
use rclinc_clipboard::platform::{ControlStream, control_is_private};
use rclinc_core::{ClipText, Command, DeviceId, Pause, Sensitivity};
use rclinc_net::MemoryLookup;
use support::{Device, MARKER, PATIENCE, pair_manually, two_devices};
use tokio::{io::AsyncReadExt, time::timeout};

/// How many clients may watch at the same time.
const MAX_SUBSCRIBERS: usize = 8;

async fn subscribe(device: &Device) -> Subscription {
    Client::new(device.path()).subscribe(false).await.unwrap()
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
    let request = Request::Subscribe { notifies: false };
    connection.send(&request, MAX_REQUEST_BYTES).await.unwrap();
    let response: Response = connection.receive(MAX_RESPONSE_BYTES).await.unwrap();
    assert!(matches!(response, Response::Subscribed { .. }));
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
    // The daemon does not wait until somebody has read the last ones.
    let raw = tokio::spawn(async move {
        let mut bytes = Vec::new();
        let _ = raw.read_to_end(&mut bytes).await;
        bytes
    });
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
    let bytes = timeout(PATIENCE, raw).await.unwrap().unwrap();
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
    match client.subscribe(false).await {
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
        another = client.subscribe(false).await.ok();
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
    assert!(client.subscribe(false).await.is_err());
    watching.pop();
    support::eventually(async || client.subscribe(false).await.is_ok()).await;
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
        Client::new(device.path()).subscribe(false).await,
        Err(ClientError::NotRunning)
    ));
}

/// A device with a group, and a function that causes an event worth a notice.
async fn sponsor() -> (Device, impl AsyncFn(&Device, u8)) {
    let device = Device::new(&MemoryLookup::new()).await;
    device.command(Command::Init { name: None }).await;
    let add = async |device: &Device, number: u8| {
        let new = DeviceId::from_bytes([number; 32]);
        let name = support::name(&format!("device {number}"));
        let device_and_name = Command::AddMember {
            device: new.into(),
            name,
        };
        device.command(device_and_name).await;
    };
    (device, add)
}

/// How often the user was told about the device with this number.
fn told(device: &Device, number: u8) -> usize {
    let notices = device.notifier.notices().into_iter();
    let name = format!("device {number} ");
    notices.filter(|notice| notice.body.contains(&name)).count()
}

#[tokio::test]
async fn either_the_daemon_or_one_subscriber_shows_notifications() {
    let (mut device, add) = sponsor().await;
    let client = Client::new(device.path());
    // Watching alone changes nothing.
    let watcher = client.subscribe(false).await.unwrap();
    add(&device, 2).await;
    assert_eq!(told(&device, 2), 1);

    let first = client.subscribe(true).await.unwrap();
    let count = client.events().await.unwrap().len() as u64;
    assert_eq!(first.events(), count);
    let second = client.subscribe(true).await.unwrap();
    add(&device, 3).await;
    assert_eq!(told(&device, 3), 0);
    // It is one of those the subscriber has to look at.
    let events = client.events().await.unwrap();
    assert_eq!(events.last().unwrap().number, first.events());

    // Another one is still there.
    drop(first);
    add(&device, 4).await;
    assert_eq!(told(&device, 4), 0);

    drop(second);
    // The daemon notices that a moment later. Devices are added until it has.
    let number = Cell::new(5);
    support::eventually(async || {
        number.update(|number| number + 1);
        add(&device, number.get()).await;
        told(&device, number.get()) == 1
    })
    .await;
    assert_eq!((told(&device, 3), told(&device, 4)), (0, 0));
    drop(watcher);
    device.stop().await;
}

#[tokio::test]
async fn the_daemon_takes_over_what_a_subscriber_cannot_show() {
    let (mut device, add) = sponsor().await;
    let client = Client::new(device.path());
    let subscription = client.subscribe(true).await.unwrap();
    let first = subscription.events();
    for number in [2, 3, 4] {
        add(&device, number).await;
        assert_eq!(told(&device, number), 0);
    }
    // The first one was shown, the second was not.
    client.take_over_notices(first + 1).await.unwrap();
    assert_eq!([2, 3, 4].map(|number| told(&device, number)), [0, 1, 1]);
    // It was not shown either, but that arrives later. Asking again does not repeat them.
    for _ in 0..2 {
        client.take_over_notices(first).await.unwrap();
    }
    add(&device, 5).await;
    assert_eq!(
        [2, 3, 4, 5].map(|number| told(&device, number)),
        [1, 1, 1, 1]
    );

    // With the next one, everything starts again.
    let again = client.subscribe(true).await.unwrap();
    add(&device, 6).await;
    assert_eq!(told(&device, 6), 0);
    drop((subscription, again));
    device.stop().await;
}

/// On Windows, one thread closes all connections. It must not wait for a client that never
/// reads, or nobody else would learn that a subscription is over.
#[tokio::test]
async fn a_client_that_does_not_read_does_not_keep_other_connections_open() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    let stuck = subscribe_raw(&device).await;
    let mut news = subscribe(&device).await;
    device.command(Command::Init { name: None }).await;
    wait_for(&mut news, Topic::Devices).await;
    device.stop().await;
    let ended = timeout(PATIENCE, async { while news.next().await.is_ok() {} });
    ended.await.unwrap();
    drop(stuck);
}
