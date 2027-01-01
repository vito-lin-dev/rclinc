//! Images between daemons with simulated clipboards, and what a daemon does with wrong ones.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

#[path = "../../rclinc-net/tests/support/mod.rs"]
mod node;
mod support;

use std::{collections::BTreeMap, process::Output};

use node::Node;
use rclinc_client::{AboutReport, Client, EventKind, THUMBNAIL_SIDE, Topic};
use rclinc_core::{
    Command, ContentHash, DeviceName, Direction, HISTORY_LEN, Image, ImageData, Input, Pause,
    PeerAddr, Selection, Sensitivity,
};
use rclinc_daemon::control::{HistoryReport, ImageState, Request, Response};
use rclinc_net::MemoryLookup;
use support::{Device, PATIENCE, eventually, pair_manually};
use tokio::{process::Command as Program, time::timeout};

const OPEN: Sensitivity = Sensitivity::NotSensitive;

/// A picture that differs with `seed`. Transparency does not change what it looks like.
fn png(width: u32, height: u32, seed: u8, has_alpha: bool) -> ImageData {
    rclinc_image::encode(width, height, has_alpha, |y, row| {
        let size = if has_alpha { 4 } else { 3 };
        for (x, pixel) in row.chunks_mut(size).enumerate() {
            let value = (x as u8) ^ (y as u8).wrapping_mul(seed);
            pixel.copy_from_slice(&[value, seed, 9, 255][..size]);
        }
        Ok(())
    })
    .unwrap()
}

fn hash(png: &ImageData) -> ContentHash {
    ContentHash::of_bytes(png.as_bytes())
}

async fn device(lookup: &MemoryLookup) -> Device {
    let mut device = Device::new(lookup).await;
    device.stop().await;
    device.images = true;
    device.start().await;
    device
}

fn texts(history: &[HistoryReport]) -> Vec<Option<&str>> {
    let items = history.iter();
    let texts = items.map(|item| item.text.as_ref().map(|text| text.as_str()));
    texts.collect()
}

#[tokio::test]
async fn invariant_s28_an_image_reaches_the_other_clipboard_once() {
    let lookup = MemoryLookup::new();
    let (a, b) = tokio::join!(device(&lookup), device(&lookup));
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "b").await;
    let picture = png(30, 20, 1, false);
    a.clipboard.copy_image(picture.clone(), OPEN);
    let arrived = b.clipboard.wait_for_image(hash(&picture));
    timeout(PATIENCE, arrived).await.unwrap();

    // Another program or the system converts the image. It looks the same, but is another file.
    let converted = png(30, 20, 1, true);
    assert_ne!(hash(&picture), hash(&converted));
    b.clipboard.copy_image(converted.clone(), OPEN);
    a.clipboard.copy_image(converted, OPEN);
    // Whatever that led to would have arrived before this text.
    b.clipboard.copy("afterwards", OPEN);
    let arrived = a.clipboard.wait_for("afterwards");
    timeout(PATIENCE, arrived).await.unwrap();
    for device in [&a, &b] {
        assert_eq!(texts(&device.history().await), [Some("afterwards"), None]);
    }
    assert!(a.clipboard.image_writes().is_empty());
    let written: Vec<_> = b.clipboard.image_writes().iter().map(Image::hash).collect();
    assert_eq!(written, [hash(&picture)]);

    // Copied again after something else, it is the newest item again, and still the same one.
    b.clipboard.copy_image(png(30, 20, 1, true), OPEN);
    let arrived = a.clipboard.wait_for_image(hash(&picture));
    timeout(PATIENCE, arrived).await.unwrap();
    for device in [&a, &b] {
        assert_eq!(texts(&device.history().await), [None, Some("afterwards")]);
    }
}

/// Real clipboards do not report what the daemon wrote, so nothing but the next write tells that
/// the one before is over.
#[tokio::test]
async fn an_earlier_of_two_images_can_be_copied_again_at_once() {
    let lookup = MemoryLookup::new();
    let (a, b) = tokio::join!(device(&lookup), device(&lookup));
    b.clipboard.know_own_images();
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "b").await;
    let (first, second) = (png(30, 20, 1, false), png(30, 20, 2, false));
    for picture in [&first, &second] {
        a.clipboard.copy_image(picture.clone(), OPEN);
        let arrived = b.clipboard.wait_for_image(hash(picture));
        timeout(PATIENCE, arrived).await.unwrap();
    }

    // Somebody copies the first one there, as a file with other bytes.
    b.clipboard.copy_image(png(30, 20, 1, true), OPEN);
    let arrived = a.clipboard.wait_for_image(hash(&first));
    timeout(PATIENCE, arrived).await.unwrap();
    for device in [&a, &b] {
        let history = device.history().await;
        assert_eq!(texts(&history), [None, None]);
        assert_eq!(history[0].hash, hash(&first).short());
    }
}

#[tokio::test]
async fn sensitive_large_and_broken_images_stay_here() {
    let lookup = MemoryLookup::new();
    let a = device(&lookup).await;
    a.command(Command::Init { name: None }).await;
    let picture = png(30, 20, 1, false);
    let broken = ImageData::new(picture.as_bytes()[..60].to_vec());
    a.clipboard.copy_image(broken, OPEN);
    a.clipboard.copy_image(picture, Sensitivity::Sensitive);
    let too_long = rclinc_core::MAX_IMAGE_SIDE + 1;
    let long = ImageData::new(header_only(too_long, 1));
    a.clipboard.copy_image(long, OPEN);
    a.clipboard.copy("afterwards", OPEN);
    eventually(async || !a.history().await.is_empty()).await;
    assert_eq!(texts(&a.history().await), [Some("afterwards")]);
    let status = a.status().await;
    assert_eq!((status.dropped_sensitive, status.dropped_too_large), (1, 1));
    let events = a.events().await;
    let kinds = events
        .iter()
        .filter(|event| event.kind == EventKind::ImageTooLarge);
    assert_eq!(kinds.count(), 1);
}

/// The beginning of a PNG file that says how large the image is, and nothing else.
fn header_only(width: u32, height: u32) -> Vec<u8> {
    let small = png(1, 1, 1, false);
    let mut bytes = small.as_bytes()[..33].to_vec();
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let crc = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    !crc
}

/// A member that announces images and sends something else.
async fn forger(lookup: &MemoryLookup, device: &Device) -> Node {
    let mut node = Node::start(7, lookup).await;
    node.engine.set_images(true);
    node.command(Command::Init { name: None });
    node.command(Command::AddMember {
        device: device.id().await.into(),
        name: DeviceName::new("daemon").unwrap(),
    });
    let member = PeerAddr::from(node.engine.id());
    device.command(Command::Join(member)).await;
    node
}

/// Lets the member copy an image and send something else to those who want it, until `done`.
async fn announce(node: &mut Node, image: Image, sent: ImageData, done: impl AsyncFn() -> bool) {
    node.forged = Some(BTreeMap::from([(image.hash(), sent)]));
    let sensitivity = OPEN;
    let actions = node
        .engine
        .handle(Input::ImageCopied { image, sensitivity });
    node.run(actions);
    tokio::select! {
        () = eventually(done) => {}
        () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
    }
}

#[tokio::test]
async fn invariant_s27_a_wrong_image_is_never_written() {
    let lookup = MemoryLookup::new();
    let device = device(&lookup).await;
    let mut node = forger(&lookup, &device).await;
    let good = |seed| png(30, 20, seed, false);
    let described = |seed| Image::png(30, 20, good(seed));
    let mut other = good(2).as_bytes().to_vec();
    *other.last_mut().unwrap() ^= 1;
    let longer = [good(1).as_bytes(), &[0]].concat();
    let truncated = good(3).as_bytes()[..good(3).len() / 2].to_vec();
    // The item has the hash and the length of what is sent, but it is not what it says.
    let honest = |width, height, bytes: Vec<u8>| {
        let data = ImageData::new(bytes);
        (Image::png(width, height, data.clone()), data)
    };
    let cases = [
        ("another length", (described(1), ImageData::new(longer))),
        ("another hash", (described(2), ImageData::new(other))),
        ("no PNG", honest(30, 20, vec![7; 500])),
        ("truncated", honest(30, 20, truncated)),
        ("a huge header", honest(30, 20, header_only(60_000, 60_000))),
        ("only a header", honest(5000, 5000, header_only(5000, 5000))),
        ("another size", honest(31, 20, good(4).as_bytes().to_vec())),
    ];
    let count = cases.len();
    let refused = async || {
        let events = device.events().await;
        let refused = events.iter().filter(|event| {
            matches!(event.kind, EventKind::Misbehaved { .. })
                && event.text.starts_with("refused an image")
        });
        refused.count()
    };
    for (number, (name, (image, sent))) in cases.into_iter().enumerate() {
        println!("{name}");
        announce(&mut node, image, sent, async || refused().await > number).await;
        assert_eq!(refused().await, number + 1, "{name}");
    }
    assert!(device.clipboard.image_writes().is_empty());
    assert_eq!(device.history().await.len(), count);

    // It goes on, and a right one still arrives.
    let image = described(5);
    let hash = image.hash();
    let arrived = async || {
        let image = device.clipboard.image();
        image.is_some_and(|image| image.hash() == hash)
    };
    announce(&mut node, image, good(5), arrived).await;
    assert_eq!(refused().await, count);
}

#[tokio::test]
async fn an_image_that_nobody_has_can_be_tried_again() {
    let lookup = MemoryLookup::new();
    let device = device(&lookup).await;
    let mut node = forger(&lookup, &device).await;
    let picture = png(30, 20, 1, false);
    let image = Image::png(30, 20, picture.clone());
    let unavailable = async || {
        let events = device.events().await;
        let kinds = events.iter().map(|event| &event.kind);
        kinds
            .filter(|kind| **kind == EventKind::ImageUnavailable)
            .count()
    };
    node.forged = Some(BTreeMap::new());
    let actions = node.engine.handle(Input::ImageCopied {
        image: image.clone(),
        sensitivity: OPEN,
    });
    node.run(actions);
    tokio::select! {
        () = eventually(async || unavailable().await == 1) => {}
        () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
    }
    assert!(device.clipboard.image_writes().is_empty());

    node.forged = Some(BTreeMap::from([(image.hash(), picture)]));
    node.run(Vec::new());
    let selection = Selection::Hash(image.hash().short().parse().unwrap());
    let copy = Request::Command(Command::Copy(selection));
    let answer = device.request(copy).await;
    assert!(matches!(answer, Response::Fetching { .. }), "{answer:?}");
    tokio::select! {
        () = eventually(async || device.clipboard.image().is_some()) => {}
        () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
    }
    assert_eq!(unavailable().await, 1);
}

/// Two paired devices that synchronise images, the second one with this direction.
async fn pair(lookup: &MemoryLookup, direction: Direction) -> (Device, Device) {
    let (a, mut b) = tokio::join!(device(lookup), device(lookup));
    a.command(Command::Init { name: None }).await;
    b.stop().await;
    b.direction = direction;
    b.start().await;
    pair_manually(&a, &b, "b").await;
    (a, b)
}

/// Where the image of the newest entry is.
async fn state(device: &Device) -> Option<ImageState> {
    device
        .history()
        .await
        .first()?
        .image
        .map(|image| image.state)
}

async fn copy_newest(device: &Device) -> Response {
    let selection = Selection::Number(1);
    device
        .request(Request::Command(Command::Copy(selection)))
        .await
}

#[tokio::test]
async fn an_image_that_is_not_wanted_at_once_is_fetched_on_demand() {
    for is_paused in [false, true] {
        let lookup = MemoryLookup::new();
        let direction = if is_paused {
            Direction::Both
        } else {
            Direction::SendOnly
        };
        let (mut a, mut b) = pair(&lookup, direction).await;
        if is_paused {
            b.command(Command::Pause(Pause { until: None })).await;
        }
        let picture = png(300, 200, 1, false);
        a.clipboard.copy_image(picture.clone(), OPEN);
        eventually(async || state(&b).await == Some(ImageState::Available)).await;
        // A text on the same way shows that nothing has been fetched or written meanwhile.
        a.clipboard.copy("later", OPEN);
        eventually(async || b.history().await.len() == 2).await;
        a.clipboard.copy_image(picture.clone(), OPEN);
        eventually(async || state(&b).await == Some(ImageState::Available)).await;
        assert!(b.clipboard.image_writes().is_empty() && b.clipboard.writes().is_empty());
        assert_eq!(
            b.request(Request::Thumbnail(Selection::Number(1))).await,
            Response::Thumbnail(None)
        );

        let mut changes = Client::new(b.path()).subscribe(false).await.unwrap();
        let entry = b.history().await.remove(0);
        let expected = Response::Fetching {
            length: picture.len(),
            hash: entry.hash,
        };
        assert_eq!(copy_newest(&b).await, expected);
        let arrived = b.clipboard.wait_for_image(hash(&picture));
        timeout(PATIENCE, arrived).await.unwrap();
        assert_eq!(state(&b).await, Some(ImageState::Here));
        let told = async { while changes.next().await.unwrap() != Topic::History {} };
        timeout(PATIENCE, told).await.unwrap();
        // Now it is here.
        assert!(matches!(copy_newest(&b).await, Response::Copied { .. }));
        assert_eq!(b.clipboard.image_writes().len(), 2);
        let entries = b.history().await;
        assert_eq!(entries.len(), 2);

        a.stop().await;
        assert_eq!(state(&b).await, Some(ImageState::Here));
        b.stop().await;
    }
}

/// Runs `rclinc copy 1` for the daemon of `device`.
async fn run_copy(device: &Device) -> Output {
    let mut program = Program::new(env!("CARGO_BIN_EXE_rclinc"));
    program.arg("--data-dir").arg(device.path());
    let output = program.args(["copy", "1"]).output();
    timeout(PATIENCE, output).await.unwrap().unwrap()
}

/// The command must not say that something has been copied before it is there.
#[tokio::test]
async fn the_copy_command_waits_for_an_image_from_another_device() {
    let lookup = MemoryLookup::new();
    let (a, b) = pair(&lookup, Direction::SendOnly).await;
    // Large enough to take a moment.
    let picture = rclinc_image::encode(1500, 1000, false, |y, row| {
        let mut value = y.wrapping_mul(0x9E37_79B9) | 1;
        for byte in row {
            value ^= value << 13;
            value ^= value >> 17;
            value ^= value << 5;
            *byte = value as u8;
        }
        Ok(())
    });
    let picture = picture.unwrap();
    a.clipboard.copy_image(picture.clone(), OPEN);
    eventually(async || state(&b).await == Some(ImageState::Available)).await;
    for _ in 0..2 {
        let output = run_copy(&b).await;
        // There is no waiting here any more.
        assert_eq!(b.clipboard.image().unwrap().data(), &picture);
        assert!(output.status.success(), "{output:?}");
        let said = String::from_utf8(output.stdout).unwrap();
        let expected = format!(
            "copied {} bytes  {}\n",
            picture.len(),
            hash(&picture).short()
        );
        assert_eq!(said, expected);
    }
}

#[tokio::test]
async fn the_copy_command_says_so_if_an_image_does_not_come() {
    let lookup = MemoryLookup::new();
    let device = device(&lookup).await;
    let mut node = forger(&lookup, &device).await;
    node.forged = Some(BTreeMap::new());
    let image = Image::png(30, 20, png(30, 20, 1, false));
    let sensitivity = OPEN;
    let copied = Input::ImageCopied { image, sensitivity };
    let actions = node.engine.handle(copied);
    node.run(actions);
    let output = tokio::select! {
        output = async {
            eventually(async || !device.history().await.is_empty()).await;
            run_copy(&device).await
        } => output,
        () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
    };
    assert!(
        !output.status.success() && output.stdout.is_empty(),
        "{output:?}"
    );
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.contains("the image could not be fetched"), "{said}");
    assert!(device.clipboard.image_writes().is_empty());
}

#[tokio::test]
async fn an_image_that_nobody_has_any_more_cannot_be_copied() {
    let lookup = MemoryLookup::new();
    let (mut a, b) = pair(&lookup, Direction::SendOnly).await;
    a.clipboard.copy_image(png(30, 20, 1, false), OPEN);
    eventually(async || state(&b).await == Some(ImageState::Available)).await;
    a.stop().await;
    eventually(async || state(&b).await == Some(ImageState::Unavailable)).await;
    assert!(matches!(copy_newest(&b).await, Response::Failed(_)));
}

#[tokio::test]
async fn images_stay_here_during_a_pause_and_on_a_device_that_only_receives() {
    let lookup = MemoryLookup::new();
    let (a, b) = pair(&lookup, Direction::ReceiveOnly).await;
    b.clipboard.copy_image(png(30, 20, 1, false), OPEN);
    a.command(Command::Pause(Pause { until: None })).await;
    a.clipboard.copy_image(png(30, 20, 2, false), OPEN);
    for device in [&a, &b] {
        device.wait_for_status(|status| status.ignored == 1).await;
        assert!(device.history().await.is_empty());
    }
    assert!(matches!(
        a.request(Request::Command(Command::Resume)).await,
        Response::Done
    ));
    let picture = png(30, 20, 3, false);
    a.clipboard.copy_image(picture.clone(), OPEN);
    let arrived = b.clipboard.wait_for_image(hash(&picture));
    timeout(PATIENCE, arrived).await.unwrap();
    assert_eq!(b.history().await.len(), 1);
}

#[tokio::test]
async fn a_device_without_images_neither_gets_nor_sends_any() {
    let lookup = MemoryLookup::new();
    let (a, b) = tokio::join!(device(&lookup), Device::new(&lookup));
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "b").await;
    let picture = png(30, 20, 1, false);
    for device in [&a, &b] {
        device.clipboard.copy_image(picture.clone(), OPEN);
        device.clipboard.copy("a text", OPEN);
    }
    eventually(async || !a.history().await.is_empty() && !b.history().await.is_empty()).await;
    b.wait_for_text("a text").await;
    eventually(async || a.history().await.len() == 2).await;
    assert_eq!(texts(&b.history().await), [Some("a text")]);
    assert!(b.clipboard.image_writes().is_empty());
    assert_eq!(
        (a.status().await.images, b.status().await.images),
        (Some(true), Some(false))
    );
    let about = |images| {
        let version = Some(env!("CARGO_PKG_VERSION").to_owned());
        Some(AboutReport {
            protocol: 2,
            version,
            images,
        })
    };
    assert_eq!(a.status().await.peers[0].about, about(false));
    assert_eq!(b.status().await.peers[0].about, about(true));
}

#[tokio::test]
async fn a_thumbnail_is_a_small_picture_of_a_valid_image() {
    let lookup = MemoryLookup::new();
    let device = device(&lookup).await;
    let mut node = forger(&lookup, &device).await;
    let thumbnail = async |number| {
        let request = Request::Thumbnail(Selection::Number(number));
        match device.request(request).await {
            Response::Thumbnail(thumbnail) => thumbnail.map(|small| small.0),
            other => panic!("{other:?}"),
        }
    };
    // Announced, but nothing valid has come.
    let picture = png(600, 300, 1, false);
    let broken = ImageData::new(picture.as_bytes()[..picture.len() / 2].to_vec());
    let image = Image::png(600, 300, broken.clone());
    let refused = async || {
        let events = device.events().await;
        events
            .iter()
            .any(|event| matches!(event.kind, EventKind::Misbehaved { .. }))
    };
    announce(&mut node, image, broken, refused).await;
    assert_eq!(thumbnail(1).await, None);

    device.clipboard.copy_image(picture.clone(), OPEN);
    device.clipboard.copy("a text", OPEN);
    eventually(async || device.history().await.len() == 3).await;
    assert_eq!(thumbnail(1).await, None, "a text");
    let small = thumbnail(2).await.unwrap();
    let side = THUMBNAIL_SIDE;
    assert_eq!(rclinc_image::size(small.as_bytes()), Ok((side, side / 2)));
    assert!(rclinc_image::check(small.as_bytes()).is_ok());
    let missing = device
        .request(Request::Thumbnail(Selection::Number(4)))
        .await;
    assert!(matches!(missing, Response::Failed(_)));
}

/// Three devices that are all connected to each other.
async fn three(lookup: &MemoryLookup) -> [Device; 3] {
    let (a, b, c) = tokio::join!(device(lookup), device(lookup), device(lookup));
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "b").await;
    pair_manually(&a, &c, "c").await;
    for device in [&a, &b, &c] {
        device.wait_for_status(|status| status.online == 2).await;
    }
    [a, b, c]
}

/// What is in the history, without where it is.
async fn hashes(device: &Device) -> Vec<String> {
    let entries = device.history().await.into_iter();
    entries.map(|entry| entry.hash).collect()
}

#[tokio::test]
async fn a_device_that_was_away_gets_the_images_of_the_others() {
    let lookup = MemoryLookup::new();
    let [mut a, b, mut c] = three(&lookup).await;
    let first = png(50, 40, 1, false);
    a.clipboard.copy_image(first.clone(), OPEN);
    for device in [&b, &c] {
        let arrived = device.clipboard.wait_for_image(hash(&first));
        timeout(PATIENCE, arrived).await.unwrap();
    }
    c.stop().await;
    let pictures = [png(50, 40, 2, false), png(50, 40, 3, false)];
    for picture in &pictures {
        a.clipboard.copy_image(picture.clone(), OPEN);
        let arrived = b.clipboard.wait_for_image(hash(picture));
        timeout(PATIENCE, arrived).await.unwrap();
    }
    b.clipboard.copy("in between", OPEN);
    a.wait_for_text("in between").await;

    c.start().await;
    eventually(async || hashes(&c).await.len() == 4).await;
    let expected = hashes(&a).await;
    assert_eq!(hashes(&b).await, expected);
    assert_eq!(hashes(&c).await, expected);
    // Also from the one that has got it from somebody else, once the first one is gone.
    c.wait_for_status(|status| status.online == 2).await;
    a.stop().await;
    c.wait_for_status(|status| status.online == 1).await;
    for (number, picture) in [(3, &pictures[0]), (3, &pictures[1])] {
        let selection = Selection::Number(number);
        let copied = c.request(Request::Command(Command::Copy(selection))).await;
        assert!(matches!(copied, Response::Fetching { .. }), "{copied:?}");
        let arrived = c.clipboard.wait_for_image(hash(picture));
        timeout(PATIENCE, arrived).await.unwrap();
        assert_eq!(c.clipboard.image().unwrap().data(), picture);
    }
    eventually(async || hashes(&b).await == hashes(&c).await).await;
}

#[tokio::test]
async fn images_copied_at_the_same_time_lead_to_the_same_result() {
    let lookup = MemoryLookup::new();
    let [a, b, c] = three(&lookup).await;
    for round in 0..5 {
        let (one, other) = (
            png(50, 40, 10 + round, false),
            png(50, 40, 20 + round, false),
        );
        a.clipboard.copy_image(one.clone(), OPEN);
        b.clipboard.copy_image(other.clone(), OPEN);
        let count = 2 * (usize::from(round) + 1);
        for device in [&a, &b, &c] {
            eventually(async || hashes(device).await.len() == count).await;
        }
        let expected = hashes(&a).await;
        let newest = [one, other]
            .into_iter()
            .find(|png| hash(png).short() == expected[0]);
        let newest = newest.unwrap();
        for device in [&a, &b, &c] {
            assert_eq!(hashes(device).await, expected);
            let arrived = device.clipboard.wait_for_image(hash(&newest));
            timeout(PATIENCE, arrived).await.unwrap();
        }
    }
    // If two devices sent something back and forth, it would come before this.
    a.clipboard.copy("a", OPEN);
    b.wait_for_text("a").await;
    b.clipboard.copy("b", OPEN);
    a.wait_for_text("b").await;
    c.wait_for_text("b").await;
    let expected = hashes(&a).await;
    assert_eq!(expected.len(), HISTORY_LEN);
    for device in [&a, &b, &c] {
        let history = device.history().await;
        assert_eq!(texts(&history)[..3], [Some("b"), Some("a"), None]);
        assert_eq!(hashes(device).await, expected);
    }
    // Each of the first two has written at most what the other one has copied.
    for device in [&a, &b] {
        assert!(device.clipboard.image_writes().len() <= 5);
    }
    assert!(c.clipboard.image_writes().len() <= 10);
}

/// Everything that the graphical interface can ask for, as it travels through the channel.
#[tokio::test]
async fn invariant_s29_clients_only_get_the_thumbnail() {
    let lookup = MemoryLookup::new();
    let device = device(&lookup).await;
    device.command(Command::Init { name: None }).await;
    let picture = png(600, 400, 77, false);
    device.clipboard.copy_image(picture.clone(), OPEN);
    eventually(async || device.history().await.len() == 1).await;
    let middle = picture.len() / 2;
    let trace = &picture.as_bytes()[middle..middle + 24];
    for request in [
        Request::Status,
        Request::Peers,
        Request::History { show: true },
        Request::Events,
        Request::Diagnose,
        Request::Thumbnail(Selection::Number(1)),
        Request::Command(Command::Copy(Selection::Number(1))),
    ] {
        let is_thumbnail = matches!(request, Request::Thumbnail(_));
        let answer = device.request(request).await;
        if is_thumbnail {
            let Response::Thumbnail(Some(small)) = &answer else {
                panic!("{answer:?}");
            };
            let (width, height) = rclinc_image::size(small.0.as_bytes()).unwrap();
            assert!(width.max(height) == THUMBNAIL_SIDE);
        }
        let bytes = postcard::to_stdvec(&answer).unwrap();
        let has_trace = bytes.windows(trace.len()).any(|window| window == trace);
        assert!(!has_trace, "{answer:?}");
    }
}
