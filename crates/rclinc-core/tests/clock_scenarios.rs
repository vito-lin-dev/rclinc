//! The logical clock: what is stored when, and what happens at its end.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::collections::BTreeSet;

use proptest::prelude::*;
use rclinc_core::{
    Action, ClipText, ClockExhausted, Command, CommandError, DeviceId, Event, Hello, Input, Item,
    LamportTs, Message, Record, Sensitivity,
};
use support::{World, key, name};

fn copied(text: &str) -> Input {
    Input::ClipboardChanged {
        text: ClipText::new(text),
        sensitivity: Sensitivity::NotSensitive,
    }
}

fn received(from: DeviceId, message: Message) -> Input {
    Input::MessageReceived { from, message }
}

fn pushed(from: DeviceId, counter: u64, text: &str) -> Input {
    let ts = LamportTs {
        counter,
        device: from,
    };
    received(from, Message::ItemPush(Item::new(ts, ClipText::new(text))))
}

fn add(device: usize) -> Command {
    Command::AddMember {
        device: key(device).id().into(),
        name: name(device),
    }
}

/// Position of the save action and of the first message.
fn save_and_send(actions: &[Action]) -> (Option<usize>, Option<usize>) {
    let find = |wanted: fn(&Action) -> bool| actions.iter().position(wanted);
    (
        find(|action| *action == Action::SaveState),
        find(|action| matches!(action, Action::Send { .. })),
    )
}

#[test]
fn invariant_s14_the_clock_is_saved_before_anything_is_sent() {
    let mut world = World::group(2);
    let engine = &mut world.nodes[0].engine;
    let mut batches = vec![engine.handle(copied("a text"))];
    let commands = [
        Command::Push(ClipText::new("another text")),
        Command::ClearHistory,
        add(5),
        Command::Revoke {
            device: key(5).id(),
            cascade: false,
        },
    ];
    for command in commands {
        batches.push(engine.execute(command).unwrap());
    }
    for actions in batches {
        let (save, send) = save_and_send(&actions);
        assert!(save.unwrap() < send.unwrap(), "{actions:?}");
    }
}

#[test]
fn invariant_s14_timestamps_are_not_reused_after_a_restart() {
    let mut world = World::group(2);
    let remote = world.id(1);
    world.input(0, pushed(remote, 100, "from far ahead"));
    world.restart(0);
    world.input(0, copied("after the restart"));
    let top = world.nodes[0].engine.history().top().unwrap().ts;
    assert_eq!(top.device, world.id(0));
    assert!(top.counter > 100, "{top:?}");
}

/// Records carry timestamps like everything else.
#[test]
fn membership_records_advance_the_clock() {
    let mut world = World::group(2);
    let from = world.id(1);
    let ts = LamportTs {
        counter: 70,
        device: from,
    };
    let record = Record::join(&key(1), key(5).id(), name(5), ts);
    world.input(0, received(from, Message::MembershipRecords(vec![record])));
    assert_eq!(world.nodes[0].engine.persistent_state().counter, 70);

    // A joining device adopts the clock of its group in the same way.
    let mut world = World::new(2);
    let ts = |counter| LamportTs {
        counter,
        device: key(0).id(),
    };
    let records = vec![
        Record::genesis(&key(0), name(0), ts(1)),
        Record::join(&key(0), key(1).id(), name(1), ts(90)),
    ];
    let sponsor = world.id(0);
    world.command(1, Command::Join(sponsor.into())).unwrap();
    world.input(1, Input::PeerConnected(sponsor));
    let hello = Message::Hello(hello(0, 2, None));
    world.input(1, received(sponsor, hello));
    let records = Message::MembershipRecords(records);
    world.input(1, received(sponsor, records));
    assert_eq!(world.nodes[1].engine.persistent_state().counter, 90);
}

fn hello(sender: usize, counter: u64, cleared_up_to: Option<LamportTs>) -> Hello {
    Hello {
        version: 1,
        name: name(sender),
        counter,
        cleared_up_to,
        history: Vec::new(),
        membership: [0; 32],
    }
}

#[test]
fn a_used_up_clock_drops_copies_and_refuses_commands() {
    let mut world = World::group(2);
    let remote = world.id(1);
    world.input(0, pushed(remote, u64::MAX, "the last item"));
    assert_eq!(world.history(0), ["the last item"]);
    assert!(world.is_connected(0, 1));

    world.input(0, copied("too late"));
    world.input(0, copied("too late as well"));
    assert_eq!(world.history(0), ["the last item"]);
    assert_eq!(world.nodes[0].engine.counters().clock_exhausted, 2);
    assert_eq!(world.nodes[0].events.last(), Some(&Event::ClockExhausted));

    let exhausted = Err(CommandError::ClockExhausted(ClockExhausted));
    let push = Command::Push(ClipText::new("no"));
    for command in [Command::ClearHistory, push, add(5)] {
        assert_eq!(world.command(0, command), exhausted);
    }
    // It stays that way after a restart instead of starting over.
    world.restart(0);
    assert_eq!(world.command(0, Command::ClearHistory), exhausted);
}

/// The step before the end still works and does not wrap around.
#[test]
fn the_last_timestamp_can_be_used_once() {
    let mut world = World::group(2);
    let remote = world.id(1);
    world.input(0, pushed(remote, u64::MAX - 1, "second to last"));
    world.input(0, copied("the last one"));
    let top = world.nodes[0].engine.history().top().unwrap().ts;
    assert_eq!(top.counter, u64::MAX);
    world.settle();
    assert_eq!(world.history(1)[0], "the last one");
    world.input(0, copied("one too many"));
    assert_eq!(world.history(0)[0], "the last one");
}

/// A limit relative to the own clock would make honest members refuse each
/// other, so any value is accepted wherever a counter can appear.
#[test]
fn every_counter_is_accepted_from_a_member() {
    let ts = |device| LamportTs {
        counter: u64::MAX,
        device,
    };
    let from = key(1).id();
    let record = Record::join(&key(1), key(5).id(), name(5), ts(from));
    let messages = [
        Message::ItemPush(Item::new(ts(from), ClipText::new("text"))),
        Message::MembershipRecords(vec![record]),
        Message::ClearHistory { up_to: ts(from) },
    ];
    for message in messages {
        let mut world = World::group(2);
        world.input(0, received(from, message));
        world.settle();
        assert!(world.is_connected(0, 1));
        assert_eq!(world.nodes[0].engine.persistent_state().counter, u64::MAX);
    }

    for hello in [hello(1, u64::MAX, None), hello(1, 1, Some(ts(from)))] {
        let mut world = World::group(2);
        world.disconnect(0, 1);
        world.input(0, Input::PeerConnected(from));
        world.input(0, received(from, Message::Hello(hello)));
        assert_eq!(world.nodes[0].engine.persistent_state().counter, u64::MAX);
        let violation = |event: &Event| matches!(event, Event::ProtocolViolation { .. });
        assert!(!world.nodes[0].events.iter().any(violation));
    }
}

/// Small, enormous and arbitrary counters in equal parts.
fn counter() -> impl Strategy<Value = u64> {
    prop_oneof![0..200u64, u64::MAX - 3..=u64::MAX, any::<u64>()]
}

fn timestamp() -> impl Strategy<Value = LamportTs> {
    (counter(), 0..4usize).prop_map(|(counter, device)| LamportTs {
        counter,
        device: key(device).id(),
    })
}

fn item() -> impl Strategy<Value = Item> {
    (timestamp(), 0..6u8)
        .prop_map(|(ts, text)| Item::new(ts, ClipText::new(format!("text {text}"))))
}

/// Whatever a member may say, sensible or not.
fn message() -> impl Strategy<Value = Message> {
    let record = (counter(), 0..4usize, 0..6usize, any::<bool>()).prop_map(
        |(counter, signer, device, join)| {
            let ts = LamportTs {
                counter,
                device: key(signer).id(),
            };
            let target = key(device).id();
            if join {
                Record::join(&key(signer), target, name(device), ts)
            } else {
                Record::revoke(&key(signer), target, ts)
            }
        },
    );
    prop_oneof![
        4 => item().prop_map(Message::ItemPush),
        2 => prop::collection::vec(item(), 0..4).prop_map(Message::HistoryItems),
        1 => prop::collection::vec(record, 0..3).prop_map(Message::MembershipRecords),
        2 => timestamp().prop_map(|up_to| Message::ClearHistory { up_to }),
        2 => (counter(), prop::option::of(timestamp()))
            .prop_map(|(counter, clear)| Message::Hello(hello(1, counter, clear))),
    ]
}

#[derive(Debug, Clone)]
enum Step {
    Copy(u8),
    Clear,
    Add(usize),
    Reconnect(usize),
    Restart,
    Receive(usize, Message),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => any::<u8>().prop_map(Step::Copy),
        1 => Just(Step::Clear),
        1 => (3..6usize).prop_map(Step::Add),
        2 => (1..3usize).prop_map(Step::Reconnect),
        1 => Just(Step::Restart),
        8 => (1..3usize, message()).prop_map(|(from, message)| Step::Receive(from, message)),
    ]
}

proptest! {
    /// Nothing a member sends makes the engine panic, use a timestamp twice or
    /// forget to store the clock.
    #[test]
    fn invariant_s14_holds_for_arbitrary_counters(steps in prop::collection::vec(step(), 0..40)) {
        let mut world = World::group(3);
        let own = world.id(0);
        let mut used = BTreeSet::new();
        for step in steps {
            let before = world.nodes[0].engine.persistent_state().counter;
            let is_foreign = matches!(step, Step::Receive(..));
            let engine = &mut world.nodes[0].engine;
            let actions = match step {
                Step::Copy(text) => engine.handle(copied(&format!("copy {text}"))),
                Step::Clear => engine.execute(Command::ClearHistory).unwrap_or_default(),
                Step::Add(device) => engine.execute(add(device)).unwrap_or_default(),
                Step::Receive(from, message) => engine.handle(received(key(from).id(), message)),
                Step::Reconnect(peer) => {
                    let peer = key(peer).id();
                    engine.handle(Input::PeerDisconnected(peer));
                    engine.handle(Input::PeerConnected(peer))
                }
                Step::Restart => {
                    world.restart(0);
                    continue;
                }
            };
            let after = world.nodes[0].engine.persistent_state().counter;
            prop_assert!(after >= before);
            let (save, send) = save_and_send(&actions);
            if after != before {
                prop_assert!(save.is_some());
                prop_assert!(send.is_none_or(|send| save < Some(send)));
            }
            // Only new timestamps in the name of this device. A member can forge
            // such items, even two with one timestamp, and they are passed on.
            // This device must not use any of those timestamps itself.
            for action in &actions {
                if let Action::Send { message: Message::ItemPush(item), .. } = action
                    && item.origin == own
                    && item.ts.counter > before
                {
                    let is_new = used.insert(item.ts);
                    prop_assert!(is_new || is_foreign);
                }
            }
            world.run(0, actions);
        }
    }
}
