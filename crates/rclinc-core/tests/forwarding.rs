//! Passing news on to members that are not connected to its source.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use proptest::prelude::*;
use rclinc_core::{
    Action, ClipText, Command, DeviceId, Event, Input, Item, LamportTs, Message, Record,
};
use support::{World, key, name};

fn ts(counter: u64, device: usize) -> LamportTs {
    LamportTs {
        counter,
        device: key(device).id(),
    }
}

/// Lets device 0 receive `message` from device 1.
fn receive(world: &mut World, message: Message) -> Vec<Action> {
    let from = world.id(1);
    let input = Input::MessageReceived { from, message };
    world.nodes[0].engine.handle(input)
}

fn receivers(actions: &[Action]) -> Vec<DeviceId> {
    let sends = actions.iter().filter_map(|action| match action {
        Action::Send { to, .. } => Some(to.clone()),
        _ => None,
    });
    sends.flatten().collect()
}

/// The first time a message is passed on to everyone but its sender, the second
/// time to nobody.
fn assert_passed_on_once(message: &Message) {
    let mut world = World::group(3);
    let first = receive(&mut world, message.clone());
    assert_eq!(receivers(&first), [world.id(2)], "{message:?}");
    let second = receive(&mut world, message.clone());
    assert_eq!(receivers(&second), [], "{message:?}");
}

#[test]
fn an_item_is_passed_on_once() {
    let item = Item::new(ts(50, 1), ClipText::new("news"));
    assert_passed_on_once(&Message::ItemPush(item.clone()));
    assert_passed_on_once(&Message::HistoryItems(vec![item]));
}

#[test]
fn a_clear_is_passed_on_once() {
    assert_passed_on_once(&Message::ClearHistory { up_to: ts(50, 1) });
}

#[test]
fn membership_records_are_passed_on_once() {
    let record = Record::join(&key(1), key(5).id(), name(5), ts(50, 1));
    assert_passed_on_once(&Message::MembershipRecords(vec![record]));
}

/// An item that does not make it into the history is no news.
#[test]
fn an_item_older_than_the_whole_history_is_not_passed_on() {
    let mut world = World::group(3);
    for n in 0..10 {
        world.copy(0, &format!("text {n}"));
        world.settle();
    }
    let old = Item::new(ts(1, 1), ClipText::new("old"));
    assert!(receive(&mut world, Message::ItemPush(old)).is_empty());
}

#[test]
fn a_copy_reaches_the_far_end_of_a_chain_without_reconnecting() {
    let mut world = World::group(3);
    world.disconnect(0, 2);
    world.copy(0, "along the chain");
    world.settle();
    assert!(!world.is_connected(0, 2));
    assert_eq!(world.history(2)[0], "along the chain");
    assert_eq!(world.nodes[2].clipboard.as_deref(), Some("along the chain"));
}

fn pushes(world: &World) -> usize {
    let sent = world.nodes.iter().flat_map(|node| &node.sent);
    sent.filter(|message| matches!(message, Message::ItemPush(_)))
        .count()
}

proptest! {
    /// The source sends N - 1 messages, every other device passes the item on
    /// to at most N - 2 others.
    #[test]
    fn one_copy_causes_a_bounded_number_of_messages(
        devices in 2..=5usize, source in any::<prop::sample::Index>(),
        choices in prop::collection::vec(any::<u8>(), 0..80),
    ) {
        let mut world = World::group(devices);
        let before = pushes(&world);
        world.copy(source.index(devices), "once");
        for choice in choices {
            world.step(usize::from(choice));
        }
        world.settle();
        for n in 0..devices {
            prop_assert_eq!(world.history(n), ["once"]);
        }
        let sent = pushes(&world) - before;
        prop_assert!(sent <= (devices - 1).pow(2), "{} messages", sent);
    }

    /// Device 2 is new and only connected to device 0. Device 1 has to hear of
    /// it before it gets its first item, or it would drop the item.
    #[test]
    fn a_new_member_is_announced_before_its_items(
        choices in prop::collection::vec(any::<u8>(), 0..60),
    ) {
        let mut world = World::new(3);
        world.command(0, Command::Init { name: None }).unwrap();
        for device in [1, 2] {
            world.add_member(0, device);
            let sponsor = world.id(0);
            world.command(device, Command::Join(sponsor.into())).unwrap();
            world.connect(0, device);
            if device == 1 {
                world.settle();
            }
        }
        // The copy is made at any point while the new device is being let in.
        let mut choices = choices.into_iter().map(usize::from);
        for choice in choices.by_ref().take(8) {
            world.step(choice);
        }
        while world.nodes[2].engine.allowed_peers().len() < 2 {
            world.step(choices.next().unwrap_or_default());
        }
        world.copy(2, "hello from the new one");
        for choice in choices {
            world.step(choice);
        }
        world.settle();
        prop_assert!(!world.is_connected(1, 2));
        prop_assert_eq!(world.history(1), ["hello from the new one"]);
        let dropped = |event: &Event| matches!(event, Event::ItemDropped { .. });
        prop_assert!(!world.nodes[1].events.iter().any(dropped));
    }
}
