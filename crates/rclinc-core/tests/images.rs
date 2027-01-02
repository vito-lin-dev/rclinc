//! Images in the shared history, and groups in which some devices only know the first version
//! of the protocol.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::collections::BTreeSet;

use proptest::prelude::*;
use rclinc_core::{
    Action, ByeReason, ClipText, Command, Direction, Event, HISTORY_LEN, Image, ImageData,
    ImageState, Input, ItemError, LamportTs, Message, Pause, Selection, Sensitivity,
    v2::{self, Capabilities, DeviceKind},
};
use support::{World, image, key};

const NEW: bool = true;
const OLD: bool = false;

fn copied(image: Image, sensitivity: Sensitivity) -> Input {
    Input::ImageCopied { image, sensitivity }
}

fn image_from(device: usize, counter: u64, width: u32) -> v2::Item {
    let device = key(device).id();
    v2::Item::image(LamportTs { counter, device }, &image(width))
}

/// Timestamps of images that any device ever had or sent.
fn image_timestamps(world: &World) -> BTreeSet<LamportTs> {
    let nodes = world.nodes.iter();
    let items = nodes.flat_map(|node| {
        let sent = node.sent_v2.iter().flat_map(|message| match message {
            v2::Message::ItemPush(item) => std::slice::from_ref(item),
            v2::Message::HistoryItems(items) => items,
            _ => &[],
        });
        sent.chain(node.engine.history().items())
    });
    let images = items.filter(|item| item.as_image().is_some());
    images.map(|item| item.ts).collect()
}

/// Nothing sent in the first version may even hint at an image.
fn first_version_knows_no_images(world: &World) -> bool {
    let images = image_timestamps(world);
    let sent = world.nodes.iter().flat_map(|node| &node.sent);
    let mut mentioned = sent.flat_map(|message| match message {
        Message::Hello(hello) => hello.history.clone(),
        Message::ItemPush(item) => vec![item.ts],
        Message::HistoryItems(items) => items.iter().map(|item| item.ts).collect(),
        _ => Vec::new(),
    });
    mentioned.all(|ts| !images.contains(&ts))
}

#[test]
fn invariant_s28_an_image_becomes_one_item_everywhere() {
    let mut world = World::group_with(&[NEW, NEW, NEW]);
    world.copy(0, "text");
    world.copy_image(0, 30);
    world.settle();
    // Copying it again changes nothing, wherever that happens.
    world.copy_image(1, 30);
    world.settle();
    for n in 0..3 {
        assert_eq!(world.history(n), ["image 30", "text"]);
    }
    // It is fetched once, and a report about our own write is not taken for a copy (S28).
    for node in &world.nodes {
        assert_eq!(node.clipboard.as_deref(), Some("image 30"));
    }
}

#[test]
fn invariant_s30_old_devices_get_every_text_and_no_image() {
    let mut world = World::group_with(&[NEW, NEW, OLD]);
    world.copy(0, "first");
    world.copy_image(1, 30);
    world.copy(2, "from the old one");
    world.settle();
    world.copy_image(0, 40);
    world.settle();
    for n in 0..2 {
        let history = world.history(n);
        assert_eq!(history.len(), 4, "{history:?}");
        assert_eq!(history[0], "image 40");
    }
    let texts = world.history(2);
    assert_eq!(texts.len(), 2, "{texts:?}");

    // Nor after it connects again, when the histories are compared.
    world.disconnect(0, 2);
    world.connect(0, 2);
    world.settle();
    assert_eq!(world.history(2), texts);
    assert!(first_version_knows_no_images(&world));
    assert!(
        world
            .nodes
            .iter()
            .all(|node| node.events.iter().all(|event| {
                !matches!(
                    event,
                    Event::ItemDropped { .. } | Event::ProtocolViolation { .. }
                )
            }))
    );
}

/// Known and documented: an image does not pass through an old device.
#[test]
fn an_old_device_in_the_middle_only_passes_texts_on() {
    let mut world = World::group_with(&[NEW, OLD, NEW]);
    world.disconnect(0, 2);
    world.copy_image(0, 30);
    world.settle();
    world.copy(0, "text");
    world.settle();
    assert_eq!(world.history(0), ["text", "image 30"]);
    assert_eq!(world.history(1), ["text"]);
    assert_eq!(world.history(2), ["text"]);

    world.connect(0, 2);
    world.settle();
    assert_eq!(world.history(2), ["text", "image 30"]);
}

#[test]
fn clearing_and_revoking_reach_both_versions() {
    let mut world = World::group_with(&[NEW, NEW, OLD, NEW]);
    world.copy(0, "text");
    world.copy_image(1, 30);
    world.settle();
    world.command(2, Command::ClearHistory).unwrap();
    world.settle();
    for n in 0..4 {
        assert!(world.history(n).is_empty(), "device {n}");
    }

    world.copy(0, "kept");
    world.settle();
    world.copy_image(3, 40);
    world.settle();
    let device = world.id(3);
    let cascade = false;
    let revoke = Command::Revoke { device, cascade };
    world.command(2, revoke).unwrap();
    world.settle();
    for n in 0..3 {
        assert_eq!(world.history(n), ["kept"], "device {n}");
        assert!(!world.nodes[n].engine.allowed_peers().contains(&device));
    }
}

/// Images push texts out of the history of new devices. An old one still has them, and offers
/// them each time it connects.
#[test]
fn texts_that_only_an_old_device_still_has_do_not_go_round_in_circles() {
    let mut world = World::group_with(&[NEW, OLD, NEW]);
    for n in 0..HISTORY_LEN {
        world.copy(0, &format!("text {n}"));
        world.settle();
    }
    for width in 1..=4 {
        world.copy_image(2, width);
        world.settle();
    }
    let before = world.history(0);
    assert_eq!(
        before[..5],
        ["image 4", "image 3", "image 2", "image 1", "text 9"]
    );
    assert_eq!(world.history(1).len(), HISTORY_LEN);

    let sent = |world: &World| world.nodes[2].sent_v2.len() + world.nodes[2].sent.len();
    let sent_before = sent(&world);
    world.disconnect(0, 1);
    world.connect(0, 1);
    world.settle();
    assert_eq!(world.history(0), before);
    assert_eq!(sent(&world), sent_before, "nothing was passed on");
}

#[test]
fn an_image_counts_as_the_newest_item_when_older_texts_arrive() {
    let mut world = World::group_with(&[NEW, NEW]);
    world.disconnect(0, 1);
    world.copy(0, "older");
    world.settle();
    // Its clock is ahead then.
    world.copy(1, "mine");
    world.settle();
    world.copy_image(1, 31);
    world.settle();
    world.connect(0, 1);
    world.settle();
    let history = world.history(1);
    assert_eq!((history.len(), history[0].as_str()), (3, "image 31"));
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("image 31"));
}

#[test]
fn invariant_s17_images_stay_here_while_nothing_is_sent() {
    let mut world = World::group_with(&[NEW, NEW]);
    world.nodes[0].engine.set_direction(Direction::ReceiveOnly);
    world.copy_image(0, 30);
    world.settle();
    world.nodes[0].engine.set_direction(Direction::Both);
    world
        .command(0, Command::Pause(Pause { until: None }))
        .unwrap();
    world.copy_image(0, 31);
    world.settle();
    assert_eq!(world.nodes[0].engine.counters().ignored, 2);
    for n in 0..2 {
        assert!(world.history(n).is_empty());
    }
}

#[test]
fn invariant_s9_sensitive_images_and_those_over_the_limits_stay_here() {
    let mut world = World::group_with(&[NEW, NEW]);
    world.input(0, copied(image(30), Sensitivity::Sensitive));
    let too_wide = Image::png(20_000, 1, ImageData::new(vec![1]));
    world.input(0, copied(too_wide, Sensitivity::NotSensitive));
    let empty = Image::png(1, 1, ImageData::new(Vec::new()));
    world.input(0, copied(empty, Sensitivity::NotSensitive));
    let counters = world.nodes[0].engine.counters();
    assert_eq!((counters.sensitive, counters.too_large), (1, 1));
    assert!(world.history(0).is_empty());

    world.input(0, copied(image(30), Sensitivity::Unknown));
    assert_eq!(world.nodes[0].engine.counters().unknown_sensitivity, 1);
    assert_eq!(world.history(0), ["image 30"]);
}

#[test]
fn images_are_off_until_they_are_turned_on() {
    let mut world = World::group_with(&[NEW, NEW]);
    world.disconnect(0, 1);
    world.nodes[1].engine.set_images(false);
    world.connect(0, 1);
    world.settle();
    let about = world.nodes[0].engine.about(&world.id(1)).unwrap();
    assert!(!about.capabilities.contains(Capabilities::RECEIVES_IMAGES));

    world.copy_image(1, 30);
    world.copy_image(0, 40);
    world.settle();
    assert_eq!(world.history(0), ["image 40"]);
    assert!(world.history(1).is_empty());
    assert!(
        world.nodes[1]
            .events
            .iter()
            .all(|event| { !matches!(event, Event::ItemDropped { .. }) })
    );

    // Whoever sends one all the same gets nowhere.
    let from = world.id(0);
    let message = v2::Message::ItemPush(image_from(0, 90, 50));
    world.input(1, Input::MessageReceivedV2 { from, message });
    assert!(world.history(1).is_empty());
    let expected = Event::ItemDropped {
        peer: from,
        error: ItemError::UnwantedImage,
    };
    assert_eq!(world.nodes[1].events.last(), Some(&expected));
}

/// Descriptions that cannot be true, or that break a limit, never reach the history.
#[test]
fn invariant_s6_impossible_descriptions_are_dropped() {
    let mut world = World::group_with(&[NEW, NEW]);
    let from = world.id(0);
    let mut too_large = image_from(0, 90, 50);
    let mut info = too_large.as_image().unwrap();
    info.bytes = u32::MAX;
    too_large.content = v2::Content::Image(info);
    let mut empty = image_from(0, 91, 50);
    empty.content = v2::Content::Image(rclinc_core::ImageInfo { width: 0, ..info });
    for (item, error) in [
        (too_large, ItemError::TooLarge),
        (empty, ItemError::EmptyImage),
    ] {
        let message = v2::Message::HistoryItems(vec![item]);
        world.input(1, Input::MessageReceivedV2 { from, message });
        let expected = Event::ItemDropped { peer: from, error };
        assert_eq!(world.nodes[1].events.last(), Some(&expected));
    }
    assert!(world.history(1).is_empty());
}

#[test]
fn devices_introduce_themselves_in_the_second_version() {
    let mut world = World::group_with(&[NEW, NEW, OLD]);
    let app = v2::AppVersion::new("0.2.0").unwrap();
    world.disconnect(0, 1);
    world.nodes[1]
        .engine
        .introduce(DeviceKind::Desktop, app.clone());
    world.connect(0, 1);
    world.settle();
    let engine = &world.nodes[0].engine;
    let about = engine.about(&world.id(1)).unwrap();
    assert_eq!(
        (about.protocol, about.kind, &about.app),
        (2, DeviceKind::Desktop, &app)
    );
    assert!(about.capabilities.contains(Capabilities::RECEIVES_IMAGES));
    let old = engine.about(&world.id(2)).unwrap();
    assert_eq!(
        (old.protocol, old.kind, old.app.as_str()),
        (1, DeviceKind::Other, "")
    );

    world.disconnect(0, 1);
    assert_eq!(world.nodes[0].engine.about(&world.id(1)), None);
}

/// The version is settled before the first message. A device that then talks about another one
/// is refused like before.
#[test]
fn a_connection_keeps_its_version() {
    for (announced, expected) in [(1, 2), (3, 2)] {
        let mut world = World::group_with(&[NEW, NEW]);
        world.disconnect(0, 1);
        let peer = world.id(1);
        let hello = v2::Message::Hello(v2::Hello {
            version: announced,
            name: support::name(1),
            counter: 1,
            cleared_up_to: None,
            history: Vec::new(),
            membership: [0; 32],
            capabilities: Capabilities::RECEIVES_IMAGES,
            kind: DeviceKind::Desktop,
            app: v2::AppVersion::default(),
        });
        let engine = &mut world.nodes[0].engine;
        engine.handle(Input::PeerConnectedV2(peer));
        let input = Input::MessageReceivedV2 {
            from: peer,
            message: hello,
        };
        let actions = engine.handle(input);
        let refused = Action::Disconnect {
            peer,
            reason: ByeReason::ProtocolError,
        };
        assert!(
            actions.contains(&refused),
            "{announced} for {expected}: {actions:?}"
        );
        assert_eq!(engine.about(&peer), None);
    }

    // A message in the other version is a leftover of an earlier connection.
    let mut world = World::group_with(&[NEW, NEW]);
    let from = world.id(1);
    let ts = image_from(1, 90, 1).ts;
    let item = rclinc_core::Item::new(ts, ClipText::new("late"));
    let message = Message::ItemPush(item);
    world.input(0, Input::MessageReceived { from, message });
    assert!(world.history(0).is_empty());
}

#[derive(Debug, Clone)]
enum Happening {
    Text { device: usize, text: u8 },
    Image { device: usize, width: u32 },
    Clear { device: usize },
    Cut { a: usize, b: usize },
    Connect { a: usize, b: usize },
    Restart { device: usize },
    Progress(Vec<u8>),
}

const DEVICES: usize = 4;

fn happening() -> impl Strategy<Value = Happening> {
    let device = 0..DEVICES;
    let link = (device.clone(), device.clone());
    prop_oneof![
        5 => (device.clone(), 0u8..14).prop_map(|(device, text)| Happening::Text { device, text }),
        5 => (device.clone(), 1u32..14)
            .prop_map(|(device, width)| Happening::Image { device, width }),
        1 => device.clone().prop_map(|device| Happening::Clear { device }),
        2 => link.clone().prop_map(|(a, b)| Happening::Cut { a, b }),
        3 => link.prop_map(|(a, b)| Happening::Connect { a, b }),
        1 => device.prop_map(|device| Happening::Restart { device }),
        8 => prop::collection::vec(any::<u8>(), 0..12).prop_map(Happening::Progress),
    ]
}

fn play(world: &mut World, happenings: &[Happening]) {
    for happening in happenings {
        match happening {
            Happening::Text { device, text } => world.copy(*device, &format!("text {text}")),
            Happening::Image { device, width } => world.copy_image(*device, *width),
            // Fails harmlessly on a revoked device.
            Happening::Clear { device } => {
                let _ = world.command(*device, Command::ClearHistory);
            }
            Happening::Cut { a, b } => world.disconnect(*a, *b),
            Happening::Connect { a, b } => world.connect(*a, *b),
            Happening::Restart { device } => world.restart(*device),
            Happening::Progress(choices) => {
                for choice in choices {
                    world.step(usize::from(*choice));
                }
            }
        }
    }
}

/// All new devices agree, all old ones agree, and what both have is the same.
fn assert_converged(
    world: &World,
    devices: &[usize],
    is_new: &[bool],
) -> Result<(), TestCaseError> {
    let (new, old): (Vec<usize>, Vec<usize>) = devices.iter().partition(|n| is_new[**n]);
    for group in [&new, &old] {
        for pair in group.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|n| &world.nodes[n].engine);
            prop_assert_eq!(a.history(), b.history());
            prop_assert_eq!(a.membership(), b.membership());
        }
    }
    if let (Some(new), Some(old)) = (new.first(), old.first()) {
        let mut texts = world.history(*new);
        texts.retain(|text| text.starts_with("text"));
        // Images take up room on new devices, so old ones may remember more texts.
        let remembered = world.history(*old);
        prop_assert!(
            remembered.starts_with(&texts),
            "{:?} {:?}",
            remembered,
            texts
        );
        let marks = [*new, *old].map(|n| world.nodes[n].engine.history().cleared_up_to());
        prop_assert_eq!(marks[0], marks[1]);
    }
    prop_assert!(first_version_knows_no_images(world));
    Ok(())
}

fn versions() -> impl Strategy<Value = Vec<bool>> {
    prop_oneof![
        1 => Just(vec![NEW; DEVICES]),
        2 => prop::collection::vec(any::<bool>(), DEVICES),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn invariant_s31_devices_of_one_version_agree_after_any_schedule(
        is_new in versions(), happenings in prop::collection::vec(happening(), 0..40),
    ) {
        let mut world = World::group_with(&is_new);
        play(&mut world, &happenings);
        world.connect_all();
        world.settle();
        assert_converged(&world, &[0, 1, 2, 3], &is_new)?;
    }

    /// The same with a revocation in the middle, which makes room for older items.
    #[test]
    fn invariant_s31_devices_agree_after_a_revocation(
        is_new in versions(), revoked in 1..DEVICES,
        before in prop::collection::vec(happening(), 0..40),
        after in prop::collection::vec(happening(), 0..15),
    ) {
        let mut world = World::group_with(&is_new);
        play(&mut world, &before);
        let device = world.id(revoked);
        let cascade = false;
        world.command(0, Command::Revoke { device, cascade }).unwrap();
        play(&mut world, &after);
        world.connect_all();
        world.settle();
        let left: Vec<_> = (0..DEVICES).filter(|n| *n != revoked).collect();
        assert_converged(&world, &left, &is_new)?;
        for n in left {
            let mut items = world.nodes[n].engine.history().items().iter();
            prop_assert!(items.all(|item| item.origin != device));
        }
    }

    /// New devices in a chain, with old ones hanging on to them.
    #[test]
    fn invariant_s31_a_chain_of_new_devices_agrees(
        happenings in prop::collection::vec(happening(), 0..30),
    ) {
        let is_new = [NEW, NEW, NEW, OLD];
        let links = [(0, 1), (1, 2), (0, 3)];
        let mut world = World::group_with(&is_new);
        for a in 0..DEVICES {
            for b in 0..a {
                if !links.contains(&(b, a)) {
                    world.disconnect(a, b);
                }
            }
        }
        let mut happenings = happenings;
        happenings.retain(|happening| match happening {
            Happening::Connect { a, b } => links.contains(&(*a.min(b), *a.max(b))),
            _ => true,
        });
        play(&mut world, &happenings);
        for (a, b) in links {
            world.connect(a, b);
        }
        world.settle();
        assert_converged(&world, &[0, 1, 2, 3], &is_new)?;
    }

    #[test]
    fn invariant_s7_the_second_decoder_survives_anything(
        noise in prop::collection::vec(any::<u8>(), 0..2048), text in ".{0,64}",
        cut in any::<prop::sample::Index>(), position in any::<prop::sample::Index>(),
        value in any::<u8>(),
    ) {
        let _ = v2::Message::from_payload(&noise);
        let ts = image_from(0, 1, 1).ts;
        let text = v2::Item::text(ts, ClipText::new(text));
        let message = v2::Message::HistoryItems(vec![image_from(0, 2, 300), text]);
        let frame = message.to_frame().unwrap();
        let mut payload = frame[rclinc_core::codec::HEADER_BYTES..].to_vec();
        let cut = cut.index(payload.len());
        prop_assert!(v2::Message::from_payload(&payload[..cut]).is_err());
        let position = position.index(payload.len());
        payload[position] = value;
        let _ = v2::Message::from_payload(&payload);
    }
}

/// A phone whose traffic costs money only gets the images that its user wants.
#[test]
fn whoever_saves_data_gets_images_only_on_request() {
    let mut world = World::group_with(&[NEW, NEW]);
    world.input(1, Input::SavesData(true));
    world.copy_image(0, 30);
    world.copy(0, "text");
    world.copy_image(0, 40);
    world.settle();
    // It knows about them, and texts come as always.
    assert_eq!(world.history(1), ["image 40", "text", "image 30"]);
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("text"));
    for width in [30, 40] {
        let state = world.nodes[1].engine.image_state(image(width).hash());
        assert_eq!(state, ImageState::Available, "{width}");
    }
    let oldest = Command::Copy(Selection::Number(3));
    world.command(1, oldest).unwrap();
    world.settle();
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("image 30"));
    let other = world.nodes[1].engine.image_state(image(40).hash());
    assert_eq!(other, ImageState::Available);

    // Without limits, the newest one comes by itself, like before.
    world.copy_image(0, 50);
    world.settle();
    world.input(1, Input::SavesData(false));
    world.settle();
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("image 50"));
}
