//! What a revoked device copied disappears everywhere and stays away.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::collections::BTreeSet;

use proptest::prelude::*;
use rclinc_core::{
    Action, ClipText, Command, DeviceId, Event, HISTORY_LEN, Input, Item, ItemError, LamportTs,
    Message,
};
use support::{World, key};

fn revoke(device: DeviceId) -> Command {
    Command::Revoke {
        device,
        cascade: false,
    }
}

fn item(counter: u64, device: usize, text: &str) -> Item {
    let ts = LamportTs {
        counter,
        device: key(device).id(),
    };
    Item::new(ts, ClipText::new(text))
}

fn push(world: &mut World, to: usize, from: usize, item: Item) {
    let from = world.id(from);
    let message = Message::ItemPush(item);
    world.input(to, Input::MessageReceived { from, message });
}

fn writes(actions: &[Action]) -> usize {
    let is_write = |action: &&Action| matches!(action, Action::WriteClipboard(_));
    actions.iter().filter(is_write).count()
}

#[test]
fn invariant_s15_items_of_a_revoked_device_disappear_and_are_refused() {
    let mut world = World::group(3);
    for (device, text) in [(0, "good"), (2, "bad"), (1, "also good")] {
        world.copy(device, text);
        world.settle();
    }
    let revoked = world.id(2);
    world.command(0, revoke(revoked)).unwrap();
    world.settle();
    for n in 0..2 {
        assert_eq!(world.history(n), ["also good", "good"]);
    }

    // A member that has not heard of the revocation passes one on.
    let sent = world.nodes[0].sent.len();
    push(&mut world, 0, 1, item(90, 2, "bad again"));
    assert_eq!(world.history(0), ["also good", "good"]);
    assert_eq!(world.nodes[0].sent.len(), sent, "not passed on");
    let (peer, error) = (world.id(1), ItemError::OriginNotMember);
    let expected = Event::ItemDropped { peer, error };
    assert_eq!(world.nodes[0].events.last(), Some(&expected));
}

/// The items of the revoked device may have pushed older ones out of the
/// history of some members. Those get them back from the others.
#[test]
fn invariant_s15_displaced_items_come_back() {
    let mut world = World::group(3);
    for n in 0..HISTORY_LEN {
        world.copy(0, &format!("good {n}"));
        world.settle();
    }
    let expected = world.history(0);
    // Only device 1 receives the flood before the revocation is known.
    world.disconnect(0, 1);
    world.disconnect(0, 2);
    for n in 0..HISTORY_LEN {
        world.copy(2, &format!("bad {n}"));
        world.settle();
    }
    assert!(world.history(1).iter().all(|text| text.starts_with("bad")));

    let revoked = world.id(2);
    world.command(0, revoke(revoked)).unwrap();
    world.connect(0, 1);
    world.settle();
    for n in 0..2 {
        assert_eq!(world.history(n), expected);
    }
}

/// A revocation must not surprise the user with an older text (D28).
#[test]
fn a_revocation_never_writes_the_clipboard() {
    let mut world = World::group(3);
    for (device, text) in [(0, "old"), (2, "bad")] {
        world.copy(device, text);
        world.settle();
    }
    let revoked = world.id(2);
    let actions = world.nodes[1].engine.execute(revoke(revoked)).unwrap();
    assert_eq!(writes(&actions), 0);
    world.run(1, actions);
    world.settle();
    assert_eq!(world.history(1), ["old"]);
    for node in &world.nodes[..2] {
        assert_eq!(node.clipboard.as_deref(), Some("bad"));
    }

    // A text that is really new is written again.
    world.copy(0, "new");
    world.settle();
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("new"));
}

/// Nor does an older text that only comes back because of the revocation.
#[test]
fn a_displaced_item_coming_back_is_not_written() {
    let mut world = World::group(3);
    world.copy(0, "good");
    world.settle();
    world.disconnect(0, 1);
    world.disconnect(0, 2);
    for n in 0..HISTORY_LEN {
        world.copy(2, &format!("bad {n}"));
        world.settle();
    }
    let clipboard = world.nodes[1].clipboard.clone();
    let revoked = world.id(2);
    world.command(1, revoke(revoked)).unwrap();
    assert!(world.history(1).is_empty());
    world.connect(0, 1);
    world.settle();
    assert_eq!(world.history(1), ["good"]);
    assert_eq!(world.nodes[1].clipboard, clipboard);
}

#[derive(Debug, Clone)]
enum Happening {
    Copy { device: usize, text: u8 },
    Clear { device: usize },
    Restart { device: usize },
    Cut { link: prop::sample::Index },
    Reconnect { link: prop::sample::Index },
    Progress(Vec<u8>),
}

/// A group in which one device gets revoked. The others stay connected with
/// each other even without it, but rarely all with all.
#[derive(Debug, Clone)]
struct Story {
    devices: usize,
    links: BTreeSet<(usize, usize)>,
    revoked: usize,
    issuer: usize,
    before: Vec<Happening>,
    after: Vec<Happening>,
}

fn happening(devices: usize) -> impl Strategy<Value = Happening> {
    let device = 0..devices;
    prop_oneof![
        8 => (device.clone(), 0u8..30).prop_map(|(device, text)| Happening::Copy { device, text }),
        1 => device.clone().prop_map(|device| Happening::Clear { device }),
        1 => device.prop_map(|device| Happening::Restart { device }),
        1 => any::<prop::sample::Index>().prop_map(|link| Happening::Cut { link }),
        2 => any::<prop::sample::Index>().prop_map(|link| Happening::Reconnect { link }),
        8 => prop::collection::vec(any::<u8>(), 0..16).prop_map(Happening::Progress),
    ]
}

fn story() -> impl Strategy<Value = Story> {
    (3..=5usize).prop_flat_map(|devices| {
        let index = any::<prop::sample::Index>;
        (
            Just((0..devices).collect::<Vec<_>>()).prop_shuffle(),
            prop::collection::vec(index(), devices),
            prop::collection::vec((0..devices, 0..devices), 0..4),
            index(),
            prop::collection::vec(happening(devices), 0..40),
            prop::collection::vec(happening(devices), 0..15),
        )
            .prop_map(move |(order, parents, extra, issuer, before, after)| {
                // Everyone is linked to someone earlier in the order. The last
                // one can therefore go without tearing the others apart.
                let tree = (1..devices).map(|n| (order[n], order[parents[n].index(n)]));
                let links = tree.chain(extra).filter(|(a, b)| a != b);
                let honest = &order[..devices - 1];
                Story {
                    devices,
                    links: links.map(|(a, b)| (a.min(b), a.max(b))).collect(),
                    revoked: order[devices - 1],
                    issuer: honest[issuer.index(honest.len())],
                    before,
                    after,
                }
            })
    })
}

impl Story {
    fn happen(&self, world: &mut World, happenings: &[Happening]) {
        let link = |index: &prop::sample::Index| *index.get(&Vec::from_iter(&self.links));
        for happening in happenings {
            match happening {
                Happening::Copy { device, text } => world.copy(*device, &format!("text {text}")),
                // Fails harmlessly on the revoked device.
                Happening::Clear { device } => {
                    let _ = world.command(*device, Command::ClearHistory);
                }
                Happening::Restart { device } => {
                    world.restart(*device);
                }
                Happening::Cut { link: index } => {
                    let (a, b) = link(index);
                    world.disconnect(*a, *b);
                }
                Happening::Reconnect { link: index } => {
                    let (a, b) = link(index);
                    world.connect(*a, *b);
                }
                Happening::Progress(choices) => {
                    for choice in choices {
                        world.step(usize::from(*choice));
                    }
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]

    #[test]
    fn invariant_s15_members_converge_without_the_revoked_items(story in story()) {
        let mut world = World::group(story.devices);
        for a in 0..story.devices {
            for b in 0..a {
                if !story.links.contains(&(b, a)) {
                    world.disconnect(a, b);
                }
            }
        }
        story.happen(&mut world, &story.before);
        let revoked = world.id(story.revoked);
        world.command(story.issuer, revoke(revoked)).unwrap();
        story.happen(&mut world, &story.after);
        for &(a, b) in &story.links {
            world.connect(a, b);
        }
        world.settle();

        let expected = &world.nodes[story.issuer].engine;
        for n in (0..story.devices).filter(|n| *n != story.revoked) {
            let engine = &world.nodes[n].engine;
            prop_assert_eq!(engine.membership(), expected.membership());
            prop_assert_eq!(engine.history(), expected.history());
            let mut items = engine.history().items().iter();
            prop_assert!(items.all(|item| item.origin != revoked));
        }
    }
}
