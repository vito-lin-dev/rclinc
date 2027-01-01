//! When the bytes of an image are fetched, from whom, and when they are forgotten.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use proptest::prelude::*;
use rclinc_core::{
    Action, Command, CommandError, ContentHash, Direction, Event, FetchError, HISTORY_LEN, Image,
    ImageData, Input, MAX_IMAGE_BYTES, MAX_RELAYED_BYTES, Pause, Selection, Sensitivity,
};
use support::{World, image};

/// An image with a file of this size.
fn sized(width: u32, bytes: usize) -> Image {
    let mut data = vec![0; bytes];
    data[..4].copy_from_slice(&width.to_be_bytes());
    Image::png(width, 1, ImageData::new(data))
}

fn new(count: usize) -> World {
    World::group_with(&vec![true; count])
}

fn clipboard(world: &World, n: usize) -> &str {
    world.nodes[n].clipboard.as_deref().unwrap_or_default()
}

/// The widths of the images that a device has.
fn stored(world: &World, n: usize) -> Vec<u32> {
    let images = world.nodes[n].engine.stored_images();
    images.map(|image| image.info().width).collect()
}

fn choose(world: &mut World, n: usize, hash: ContentHash) -> Result<(), CommandError> {
    let prefix = hash.short().parse().unwrap();
    world.command(n, Command::Copy(Selection::Hash(prefix)))
}

/// Delivers messages until a device asks for an image, and returns the request.
fn until_fetch(world: &mut World, n: usize) -> support::Fetch {
    while world.nodes[n].fetches.is_empty() {
        assert!(world.step(0), "nothing is fetched");
    }
    world.nodes[n].fetches[0]
}

/// Lets a request end with an error.
fn fail(world: &mut World, n: usize, error: FetchError) {
    let fetch = world.nodes[n].fetches.pop_front().unwrap();
    let result = Err(error);
    world.input(
        n,
        Input::ImageFetched {
            id: fetch.id,
            result,
        },
    );
}

fn count(world: &World, n: usize, event: &Event) -> usize {
    let events = world.nodes[n].events.iter();
    events.filter(|other| *other == event).count()
}

#[test]
fn the_newest_image_is_fetched_and_written() {
    let mut world = new(3);
    world.copy_image(0, 30);
    world.settle();
    for n in 0..3 {
        assert_eq!(clipboard(&world, n), "image 30");
        assert_eq!(stored(&world, n), [30]);
        assert_eq!(world.history(n), ["image 30"]);
    }
}

/// Only what is still the newest item may replace the clipboard.
#[test]
fn an_image_that_comes_too_late_is_only_kept() {
    let mut world = new(2);
    world.copy_image(0, 30);
    let fetch = until_fetch(&mut world, 1);
    world.nodes[1].fetches.clear();
    world.copy(0, "newer");
    world.settle();
    let result = Ok(image(30));
    world.input(
        1,
        Input::ImageFetched {
            id: fetch.id,
            result,
        },
    );
    assert_eq!(clipboard(&world, 1), "newer");
    assert_eq!(stored(&world, 1), [30]);
}

#[test]
fn nothing_is_fetched_while_nothing_would_be_written() {
    let mut world = new(3);
    world.nodes[1].engine.set_direction(Direction::SendOnly);
    let pause = Pause { until: None };
    world.command(2, Command::Pause(pause)).unwrap();
    world.copy_image(0, 30);
    world.settle();
    for n in 1..3 {
        assert_eq!(world.history(n), ["image 30"]);
        assert_eq!(world.nodes[n].clipboard, None);
        assert!(stored(&world, n).is_empty());
    }
    // It also stops what has begun.
    let mut world = new(2);
    world.copy_image(0, 30);
    until_fetch(&mut world, 1);
    world.command(1, Command::Pause(pause)).unwrap();
    assert!(world.nodes[1].fetches.is_empty(), "cancelled");
}

#[test]
fn a_large_image_waits_for_a_direct_connection() {
    let limit = usize::try_from(MAX_RELAYED_BYTES).unwrap();
    for (bytes, waits) in [(limit, false), (limit + 1, true)] {
        let mut world = new(2);
        let peer = world.id(0);
        let path = |is_relayed| Input::PathChanged { peer, is_relayed };
        world.input(1, path(true));
        world.copy_picture(0, sized(30, bytes));
        world.settle();
        assert_eq!(stored(&world, 1).is_empty(), waits, "{bytes} bytes");
        world.input(1, path(false));
        world.settle();
        assert_eq!(clipboard(&world, 1), "image 30");
    }

    // The user can have it at once.
    let mut world = new(2);
    let peer = world.id(0);
    let is_relayed = true;
    world.input(1, Input::PathChanged { peer, is_relayed });
    let large = sized(30, limit + 1);
    world.copy_picture(0, large.clone());
    world.settle();
    choose(&mut world, 1, large.hash()).unwrap();
    world.settle();
    assert_eq!(clipboard(&world, 1), "image 30");
}

/// A device without a relay in between is asked first, and the others after it.
#[test]
fn the_next_device_is_asked_if_one_fails() {
    let mut world = new(3);
    let far = world.id(0);
    let near = world.id(1);
    let is_relayed = true;
    world.input(
        2,
        Input::PathChanged {
            peer: far,
            is_relayed,
        },
    );
    // It has to know of both before it asks.
    let pause = Pause { until: None };
    world.command(2, Command::Pause(pause)).unwrap();
    world.copy_image(0, 30);
    world.settle();
    world.command(2, Command::Resume).unwrap();
    choose(&mut world, 2, image(30).hash()).unwrap();
    assert_eq!(world.nodes[2].fetches[0].from, near);
    fail(&mut world, 2, FetchError::NotThere);
    assert_eq!(world.nodes[2].fetches[0].from, far);
    world.settle();
    assert_eq!(clipboard(&world, 2), "image 30");
    assert_eq!(count(&world, 2, &Event::ImageUnavailable), 0);
}

#[test]
fn the_user_hears_of_it_once_if_nobody_can_send_an_image() {
    let mut world = new(2);
    world.copy_image(0, 30);
    until_fetch(&mut world, 1);
    fail(&mut world, 1, FetchError::TimedOut);
    assert!(world.nodes[1].fetches.is_empty(), "nobody is left");
    world.settle();
    assert_eq!(count(&world, 1, &Event::ImageUnavailable), 1);
    assert_eq!(world.nodes[1].clipboard, None);

    // The user tries again, without and with success.
    let hash = image(30).hash();
    for (n, works) in [(2, false), (3, true)] {
        choose(&mut world, 1, hash).unwrap();
        if !works {
            fail(&mut world, 1, FetchError::Interrupted);
        }
        world.settle();
        assert_eq!(count(&world, 1, &Event::ImageUnavailable), 2, "try {n}");
        assert_eq!(clipboard(&world, 1) == "image 30", works);
    }
}

#[test]
fn invariant_s27_a_wrong_image_is_reported_and_not_written() {
    let mut world = new(2);
    world.copy_image(0, 30);
    let peer = world.id(0);
    until_fetch(&mut world, 1);
    let error = FetchError::Invalid("the image is damaged");
    fail(&mut world, 1, error.clone());
    let refused = Event::ImageRefused { peer, error };
    assert_eq!(count(&world, 1, &refused), 1);

    // Nor does the engine take an image that it did not ask for.
    let mut world = new(2);
    world.copy_image(0, 30);
    let id = until_fetch(&mut world, 1).id;
    world.nodes[1].fetches.clear();
    let result = Ok(image(31));
    world.input(1, Input::ImageFetched { id, result });
    world.settle();
    assert_eq!(world.nodes[1].clipboard, None);
    assert!(stored(&world, 1).is_empty());
    let result = Ok(image(30));
    world.input(1, Input::ImageFetched { id, result });
    assert!(stored(&world, 1).is_empty(), "an answer counts once");
}

#[test]
fn a_lost_connection_is_not_the_end() {
    let mut world = new(2);
    world.copy_image(0, 30);
    until_fetch(&mut world, 1);
    world.disconnect(0, 1);
    assert!(world.nodes[1].fetches.is_empty(), "cancelled");
    assert_eq!(count(&world, 1, &Event::ImageUnavailable), 0);
    world.connect(0, 1);
    world.settle();
    assert_eq!(clipboard(&world, 1), "image 30");
    assert_eq!(world.history(1), ["image 30"]);
}

#[test]
fn an_image_goes_with_its_item() {
    // Cleared.
    let mut world = new(2);
    world.copy_image(0, 30);
    world.settle();
    world.command(0, Command::ClearHistory).unwrap();
    world.settle();
    for n in 0..2 {
        assert!(stored(&world, n).is_empty());
    }

    // Pushed out by newer items.
    world.copy_image(0, 31);
    world.settle();
    for text in 0..HISTORY_LEN {
        assert_eq!(stored(&world, 1), [31]);
        world.copy(1, &format!("text {text}"));
        world.settle();
    }
    for n in 0..2 {
        assert!(stored(&world, n).is_empty());
    }

    // Copied on a device that is revoked.
    let mut world = new(3);
    world.copy_image(2, 32);
    world.settle();
    let device = world.id(2);
    let cascade = false;
    world
        .command(0, Command::Revoke { device, cascade })
        .unwrap();
    world.settle();
    for n in 0..2 {
        assert!(stored(&world, n).is_empty());
    }

    // Still on its way.
    let mut world = new(2);
    world.copy_image(0, 33);
    until_fetch(&mut world, 1);
    world.command(1, Command::ClearHistory).unwrap();
    assert!(world.nodes[1].fetches.is_empty(), "cancelled");
}

/// Five images of the largest size are too much for one device. What it forgot, it can get from
/// another one that still has it.
#[test]
fn a_forgotten_image_can_be_fetched_again() {
    let mut world = new(2);
    let images: Vec<_> = (1..=5).map(|width| sized(width, MAX_IMAGE_BYTES)).collect();
    // The other one only has the first of them.
    world.copy_picture(0, images[0].clone());
    world.settle();
    world.nodes[1].engine.set_direction(Direction::SendOnly);
    for image in &images[1..] {
        world.copy_picture(0, image.clone());
        world.settle();
    }
    assert_eq!(stored(&world, 0), [2, 3, 4, 5]);
    assert_eq!(stored(&world, 1), [1]);
    assert_eq!(world.history(0).len(), 5, "the history does not care");

    choose(&mut world, 0, images[0].hash()).unwrap();
    world.settle();
    assert_eq!(clipboard(&world, 0), "image 1");
    assert_eq!(stored(&world, 0), [3, 4, 5, 1]);
    for n in 0..2 {
        assert_eq!(world.history(n)[0], "image 1");
    }

    // Nobody has the second one any more.
    choose(&mut world, 0, images[1].hash()).unwrap();
    world.settle();
    assert_eq!(count(&world, 0, &Event::ImageUnavailable), 1);
    assert_eq!(clipboard(&world, 0), "image 1");
    // Without any connection, that is clear at once.
    world.disconnect(0, 1);
    let result = choose(&mut world, 0, images[1].hash());
    assert_eq!(result, Err(CommandError::NoImage));
}

#[test]
fn an_old_image_can_be_copied_again() {
    let mut world = new(2);
    world.copy_image(0, 30);
    world.settle();
    world.copy(0, "text");
    world.settle();
    choose(&mut world, 1, image(30).hash()).unwrap();
    world.settle();
    for n in 0..2 {
        assert_eq!(world.history(n), ["image 30", "text"]);
        assert_eq!(clipboard(&world, n), "image 30");
    }
}

/// Two large images at the same time are enough: one that was chosen, and the newest one.
#[test]
fn few_images_are_fetched_at_once() {
    let mut world = new(2);
    world.nodes[1].engine.set_direction(Direction::SendOnly);
    for width in [1, 2, 3] {
        world.copy_image(0, width);
        world.settle();
    }
    choose(&mut world, 1, image(1).hash()).unwrap();
    choose(&mut world, 1, image(2).hash()).unwrap();
    let asked = |world: &World| -> Vec<_> {
        let fetches = world.nodes[1].fetches.iter();
        fetches.map(|fetch| fetch.hash).collect()
    };
    assert_eq!(asked(&world), [image(2).hash()], "the last choice counts");
    world.nodes[1].engine.set_direction(Direction::Both);
    for width in [4, 5] {
        world.copy_image(0, width);
        while world.history(1)[0] != format!("image {width}") {
            // Only messages and reports; the requests stay.
            let mut waiting = std::mem::take(&mut world.nodes[1].fetches);
            assert!(world.step(0));
            let added = std::mem::take(&mut world.nodes[1].fetches);
            waiting.extend(added);
            world.nodes[1].fetches = waiting;
        }
    }
    let hashes = asked(&world);
    assert!(hashes.contains(&image(2).hash()) && hashes.contains(&image(5).hash()));
}

#[test]
fn an_image_that_is_too_large_is_mentioned() {
    let mut world = new(1);
    world.copy_picture(0, sized(1, MAX_IMAGE_BYTES + 1));
    world.settle();
    assert_eq!(count(&world, 0, &Event::ImageTooLarge), 1);
    assert!(stored(&world, 0).is_empty());
    assert!(world.history(0).is_empty());
}

/// Systems convert images and tell of that as if somebody had copied them again.
#[test]
fn invariant_s28_an_image_can_be_reported_more_than_once() {
    let mut world = new(2);
    world.copy_image(0, 30);
    world.settle();
    let ts = world.nodes[0].engine.history().items()[0].ts;
    let report = |world: &mut World| {
        let sensitivity = Sensitivity::NotSensitive;
        let image = image(30);
        world.input(1, Input::ImageCopied { image, sensitivity });
        world.settle();
    };
    // Newer items that are not written here do not change what is in this clipboard.
    world.nodes[1].engine.set_direction(Direction::SendOnly);
    world.copy(0, "text");
    world.settle();
    for _ in 0..3 {
        report(&mut world);
        assert_eq!(world.history(0), ["text", "image 30"]);
        assert_eq!(world.nodes[0].engine.history().items()[1].ts, ts);
    }

    // After something else, it was copied again.
    world.copy(1, "other");
    world.settle();
    report(&mut world);
    assert_eq!(world.history(0), ["image 30", "other", "text"]);
}

/// A report about an older write may still be on its way until the newer image is there.
#[test]
fn invariant_s28_a_late_report_about_an_older_image_is_no_copy() {
    for is_written in [false, true] {
        let mut world = new(2);
        // Nothing is reported on its own here.
        world.nodes[1].is_silent = true;
        for number in [1, 2] {
            world.copy_image(0, number);
            world.settle();
        }
        assert_eq!(world.history(1), ["image 2", "image 1"]);
        if is_written {
            world.input(1, Input::ImageWritten(image(2).hash()));
        }
        let sensitivity = Sensitivity::NotSensitive;
        let image = image(1);
        world.input(1, Input::ImageCopied { image, sensitivity });
        world.settle();
        let expected = match is_written {
            false => ["image 2", "image 1"],
            true => ["image 1", "image 2"],
        };
        assert_eq!(world.history(0), expected);
        assert_eq!(world.history(1), expected);
    }
}

/// Also if the same image was written twice, a report about it settles nothing that is newer.
#[test]
fn invariant_s28_our_own_image_stays_ours_once_it_is_there() {
    let mut world = new(2);
    world.nodes[1].is_silent = true;
    for number in [1, 2, 1] {
        world.copy_image(0, number);
        world.settle();
    }
    for number in [1, 2, 1] {
        world.input(1, Input::ImageWritten(image(number).hash()));
    }
    for _ in 0..3 {
        let sensitivity = Sensitivity::NotSensitive;
        let image = image(1);
        world.input(1, Input::ImageCopied { image, sensitivity });
    }
    world.settle();
    assert_eq!(world.history(0), ["image 1", "image 2"]);
    assert_eq!(world.sent_items(1), 0);
}

#[test]
fn an_image_that_was_too_large_to_read_is_mentioned() {
    let mut world = new(1);
    let input = |sensitivity| Input::LargeImageCopied { sensitivity };
    world.input(0, input(Sensitivity::Sensitive));
    assert_eq!(count(&world, 0, &Event::ImageTooLarge), 0);
    world.input(0, input(Sensitivity::Unknown));
    assert_eq!(count(&world, 0, &Event::ImageTooLarge), 1);
    assert_eq!(world.nodes[0].engine.counters().too_large, 1);
}

#[test]
fn actions_do_not_show_an_image() {
    let mut world = new(1);
    let data = b"RCLINC_TEST_MARKER_image".to_vec();
    let picture = Image::png(1, 1, ImageData::new(data));
    world.copy_picture(0, picture.clone());
    world.settle();
    let action = Action::WriteImage(picture);
    let debug = format!("{action:?} {:?}", world.nodes[0].engine);
    assert!(debug.contains("ImageData(24 bytes)"));
    assert!(!debug.contains("RCLINC_TEST") && !debug.contains("82, 67, 76"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Whatever happened before, everyone ends up with the image that was copied last.
    #[test]
    fn clipboards_converge_on_the_newest_image(
        copies in prop::collection::vec((0..3usize, 1u32..6, any::<bool>()), 0..12),
        cuts in prop::collection::vec((0..3usize, 0..3usize), 0..4),
        choices in prop::collection::vec(any::<u8>(), 0..120), last in 0..3usize,
    ) {
        let mut world = new(3);
        let mut choices = choices.into_iter().map(usize::from);
        let mut cuts = cuts.into_iter();
        for (device, number, is_image) in copies {
            if is_image {
                world.copy_image(device, number);
            } else {
                world.copy(device, &format!("text {number}"));
            }
            for choice in choices.by_ref().take(8) {
                world.step(choice);
            }
            if let Some((a, b)) = cuts.next() {
                world.disconnect(a, b);
            }
        }
        world.connect_all();
        world.settle();
        world.copy_image(last, 99);
        world.settle();
        for n in 0..3 {
            prop_assert_eq!(clipboard(&world, n), "image 99");
            prop_assert_eq!(&world.history(n), &world.history(0));
            prop_assert!(world.nodes[n].fetches.is_empty());
        }
    }
}
