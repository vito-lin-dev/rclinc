//! The bytes of images between real endpoints.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::time::{Duration, Instant};

use rclinc_core::{
    ClipText, Command, ContentHash, Event, FetchError, Image, ImageData, Input, MAX_IMAGE_BYTES,
    Sensitivity, v2,
};
use rclinc_net::{MemoryLookup, NetEvent, Progress};
use support::{Node, PATIENCE, drive, join, key};
use tokio::time::timeout;

async fn pair() -> (Node, Node) {
    let lookup = MemoryLookup::new();
    let (mut a, mut b) = tokio::join!(Node::start(1, &lookup), Node::start(2, &lookup));
    a.engine.set_images(true);
    b.engine.set_images(true);
    join(&mut a, &mut b).await;
    (a, b)
}

fn copy(node: &mut Node, width: u32, bytes: usize) -> Image {
    let image = Image::png(width, 1, ImageData::new(vec![7; bytes]));
    let actions = node.engine.handle(Input::ImageCopied {
        image: image.clone(),
        sensitivity: Sensitivity::NotSensitive,
    });
    node.run(actions);
    image
}

#[tokio::test]
async fn an_image_arrives_and_can_be_passed_on() {
    let (mut a, mut b) = pair().await;
    let image = copy(&mut a, 40, 300_000);
    drive(&mut a, &mut b, |_, b| !b.clipboard.is_empty()).await;
    assert_eq!(b.clipboard, ["image 40x1"]);
    assert_eq!(b.engine.stored_images().next(), Some(&image));

    // Both answer from what they have.
    let fetch = |from: &Node, to: &Node| {
        let length = image.info().bytes;
        from.network
            .fetch_image(to.engine.id(), image.hash(), length, &Progress::default())
    };
    for fetch in [fetch(&a, &b), fetch(&b, &a)] {
        let data = timeout(PATIENCE, fetch).await.unwrap().unwrap();
        assert_eq!(&data, image.data());
    }
    // Clearing the history takes the images away on both.
    a.command(Command::ClearHistory);
    drive(&mut a, &mut b, |_, b| b.engine.history().items().is_empty()).await;
    for fetch in [fetch(&a, &b), fetch(&b, &a)] {
        let result = timeout(PATIENCE, fetch).await.unwrap();
        assert_eq!(result, Err(FetchError::NotThere));
    }
    // Someone without a connection has nothing.
    let hash = ContentHash::of("");
    let fetch = a
        .network
        .fetch_image(key(9).id(), hash, 1, &Progress::default());
    assert_eq!(fetch.await, Err(FetchError::Interrupted));
}

/// The largest image must not hold up what is copied meanwhile.
#[tokio::test]
async fn texts_stay_quick_beside_a_large_image() {
    let (mut a, b) = pair().await;
    let image = copy(&mut a, 40, MAX_IMAGE_BYTES);
    let ts = a.engine.history().items()[0].ts;
    let started = Instant::now();
    let length = image.info().bytes;
    let id = a.engine.id();
    let progress = Progress::default();
    let mut fetch = std::pin::pin!(b.network.fetch_image(id, image.hash(), length, &progress));

    // Messages go back and forth as fast as they can until the image is there.
    let (mut a_events, mut b_events) = (a.events, b.events);
    let mut times = Vec::new();
    let data = loop {
        let round = async {
            let started = Instant::now();
            let message = v2::Message::ClearHistory { up_to: ts };
            a.network.send_v2(key(2).id(), message.clone());
            while !matches!(b_events.recv().await, Some(NetEvent::MessageV2(_, it)) if it == message)
            {
            }
            b.network.send_v2(key(1).id(), message.clone());
            while !matches!(a_events.recv().await, Some(NetEvent::MessageV2(_, it)) if it == message)
            {
            }
            started.elapsed()
        };
        tokio::select! {
            data = &mut fetch => break data.unwrap(),
            time = round => times.push(time),
            () = tokio::time::sleep(PATIENCE) => panic!("nothing arrives"),
        }
    };
    let whole = started.elapsed();
    assert_eq!(data.len(), MAX_IMAGE_BYTES);
    let slowest = times.iter().max().copied().unwrap_or(Duration::MAX);
    println!(
        "{} rounds within {whole:?}, the slowest took {slowest:?}",
        times.len()
    );
    assert!(times.len() >= 3, "{times:?} within {whole:?}");
    assert!(slowest < whole / 2, "{times:?} within {whole:?}");
}

/// A copied text is the newest item at once, and the image that was on its way stays away.
#[tokio::test]
async fn a_newer_text_overtakes_a_large_image() {
    let (mut a, mut b) = pair().await;
    copy(&mut a, 40, MAX_IMAGE_BYTES);
    a.command(Command::Push(ClipText::new("newer")));
    drive(&mut a, &mut b, |_, b| !b.clipboard.is_empty()).await;
    assert_eq!(b.clipboard, ["newer"]);
    drive(&mut a, &mut b, |_, b| {
        b.engine.stored_images().next().is_some()
    })
    .await;
    assert_eq!(b.clipboard, ["newer"]);
    assert_eq!(b.engine.history().items().len(), 2);
    let is_trouble = |event: &&Event| matches!(event, Event::ImageUnavailable);
    assert_eq!(b.log.iter().find(is_trouble), None);
}
