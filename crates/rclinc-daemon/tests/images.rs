//! Images between daemons with simulated clipboards, and what a daemon does with wrong ones.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

#[path = "../../rclinc-net/tests/support/mod.rs"]
mod node;
mod support;

use std::collections::BTreeMap;

use node::Node;
use rclinc_client::EventKind;
use rclinc_core::{
    Command, ContentHash, DeviceName, Image, ImageData, Input, PeerAddr, Selection, Sensitivity,
};
use rclinc_daemon::control::{HistoryReport, Request, Response};
use rclinc_net::MemoryLookup;
use support::{Device, PATIENCE, eventually, pair_manually};
use tokio::time::timeout;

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
    assert!(matches!(answer, Response::Copied { .. }), "{answer:?}");
    tokio::select! {
        () = eventually(async || device.clipboard.image().is_some()) => {}
        () = async { loop { node.next().await } } => unreachable!("it goes on forever"),
    }
    assert_eq!(unavailable().await, 1);
}
