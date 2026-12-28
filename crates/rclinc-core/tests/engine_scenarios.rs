//! Behaviour of the engine in specific situations.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_core::{
    ByeReason, ClipText, Command, CommandError, ContentHash, DeviceId, Event, GroupStatus,
    HISTORY_LEN, HashPrefix, Hello, Input, Item, ItemError, LamportTs, MAX_TEXT_BYTES, Message,
    PeerAddr, Record, Selection, Sensitivity, VersionGap,
};
use support::{MARKER, World, key, name};

fn changed(text: &str, sensitivity: Sensitivity) -> Input {
    Input::ClipboardChanged {
        text: ClipText::new(text),
        sensitivity,
    }
}

fn revoke(device: DeviceId) -> Command {
    Command::Revoke {
        device,
        cascade: false,
    }
}

#[test]
fn a_copied_text_reaches_the_other_clipboards() {
    let mut world = World::group(3);
    world.copy(1, "hello 世界");
    world.settle();
    for n in 0..3 {
        assert_eq!(world.history(n), ["hello 世界"]);
        assert_eq!(world.nodes[n].clipboard.as_deref(), Some("hello 世界"));
    }
}

#[test]
fn own_writes_are_not_sent_again() {
    let mut world = World::group(2);
    world.copy(0, "a");
    world.settle();
    assert_eq!(world.sent_items(0), 1);
    assert_eq!(world.sent_items(1), 0);
}

#[test]
fn a_late_report_about_an_older_write_is_not_mistaken_for_a_copy() {
    let mut world = World::group(2);
    let from = world.id(0);
    for (counter, text) in [(50, "first"), (51, "second")] {
        let ts = LamportTs {
            counter,
            device: from,
        };
        let message = Message::ItemPush(Item::new(ts, ClipText::new(text)));
        world.input(1, Input::MessageReceived { from, message });
    }
    // Both items were written before the first change report comes in.
    for text in ["first", "second"] {
        world.input(1, changed(text, Sensitivity::NotSensitive));
    }
    assert_eq!(world.sent_items(1), 0);
    assert_eq!(world.history(1), ["second", "first"]);

    // Once the reports are settled the same text counts as a copy again.
    world.input(1, changed("first", Sensitivity::NotSensitive));
    assert_eq!(world.sent_items(1), 1);
    assert_eq!(world.history(1), ["first", "second"]);
}

#[test]
fn copying_a_text_again_moves_it_to_the_top() {
    let mut world = World::group(2);
    for text in ["a", "b", "a", "a"] {
        world.copy(0, text);
        world.settle();
    }
    assert_eq!(world.history(1), ["a", "b"]);
    assert_eq!(world.sent_items(0), 3, "the repeated copy is not sent");
}

#[test]
fn a_user_can_copy_back_a_text_that_was_received_earlier() {
    let mut world = World::group(2);
    for text in ["remote 1", "remote 2"] {
        world.copy(0, text);
        world.settle();
    }
    world.copy(1, "remote 1");
    world.settle();
    assert_eq!(world.history(0), ["remote 1", "remote 2"]);
    assert_eq!(world.nodes[0].clipboard.as_deref(), Some("remote 1"));
}

#[test]
fn invariant_s5_sensitive_text_enters_no_history_and_is_not_sent() {
    let mut world = World::group(2);
    let sent = world.nodes[0].sent.len();
    let secret = format!("{MARKER}secret");
    world.input(0, changed(&secret, Sensitivity::Sensitive));
    world.settle();
    assert!(world.history(0).is_empty());
    assert!(world.history(1).is_empty());
    assert_eq!(world.nodes[0].sent.len(), sent);
    assert_eq!(world.nodes[0].engine.counters().sensitive, 1);
}

#[test]
fn unsuitable_texts_are_dropped_and_counted() {
    let mut world = World::group(2);
    let too_large = "a".repeat(MAX_TEXT_BYTES + 1);
    world.input(0, changed("", Sensitivity::NotSensitive));
    world.input(0, changed(&too_large, Sensitivity::NotSensitive));
    world.input(0, changed("fine", Sensitivity::Unknown));
    world.settle();
    assert_eq!(world.history(1), ["fine"]);
    let counters = world.nodes[0].engine.counters();
    assert_eq!(
        (
            counters.sensitive,
            counters.too_large,
            counters.unknown_sensitivity
        ),
        (0, 1, 1)
    );
    assert_eq!(
        world.command(0, Command::Push(ClipText::new(too_large))),
        Err(CommandError::UnsuitableText)
    );
}

#[test]
fn a_history_of_maximum_size_items_is_fetched_after_a_restart() {
    let mut world = World::group(2);
    for n in 0..HISTORY_LEN {
        let text = format!("{n}").repeat(MAX_TEXT_BYTES);
        world
            .command(0, Command::Push(ClipText::new(text)))
            .unwrap();
        world.settle();
    }
    let before = world.history(1);
    assert_eq!(before.len(), HISTORY_LEN);

    world.restart(1);
    assert!(world.history(1).is_empty());
    world.connect_all();
    world.settle();
    assert!(world.history(1) == before);
}

#[test]
fn a_restarted_device_continues_its_clock() {
    let mut world = World::group(2);
    world.copy(0, "before");
    world.settle();
    let before = world.nodes[1].engine.persistent_state().counter;
    world.restart(1);
    // Still offline: the new item must nevertheless be the newest one.
    world.copy(1, "after");
    world.settle();
    assert!(world.nodes[1].engine.history().top().unwrap().ts.counter > before);
    world.connect_all();
    world.settle();
    assert_eq!(world.history(0), ["after", "before"]);
}

#[test]
fn clearing_reaches_everyone_and_leaves_the_clipboard_alone() {
    let mut world = World::group(3);
    world.copy(0, "a");
    world.settle();
    world.disconnect(0, 2);
    world.disconnect(1, 2);
    world.command(1, Command::ClearHistory).unwrap();
    world.settle();
    assert!(world.history(0).is_empty());
    assert_eq!(world.history(2), ["a"], "still offline");

    world.connect_all();
    world.settle();
    for n in 0..3 {
        assert!(world.history(n).is_empty());
        assert_eq!(world.nodes[n].clipboard.as_deref(), Some("a"));
    }
    // The mark survives a restart.
    world.restart(1);
    world.connect_all();
    world.settle();
    assert!(world.history(1).is_empty());
}

#[test]
fn new_members_are_announced_with_their_introducer() {
    let mut world = World::new(3);
    world.command(0, Command::Init { name: None }).unwrap();
    for (introducer, device) in [(0, 1), (1, 2)] {
        world.add_member(introducer, device);
        let sponsor = world.id(introducer);
        world
            .command(device, Command::Join(sponsor.into()))
            .unwrap();
        world.connect(introducer, device);
        world.settle();
    }
    let expected = Event::DeviceJoined {
        device: world.id(2),
        name: name(2),
        introducer: world.id(1),
        introducer_revoked: false,
    };
    assert!(world.nodes[0].events.contains(&expected));
    assert_eq!(world.nodes[2].engine.status(), GroupStatus::Member);
    // Device 0 trusts device 2 without ever having paired with it.
    assert!(world.nodes[0].engine.allowed_peers().contains(&world.id(2)));
}

#[test]
fn a_revoked_device_is_disconnected_and_learns_about_it() {
    let mut world = World::group(3);
    let revoked = world.id(2);
    world.command(0, revoke(revoked)).unwrap();
    world.settle();
    assert!(!world.is_connected(0, 2));
    assert!(!world.is_connected(1, 2));
    assert!(world.is_connected(0, 1));
    assert_eq!(world.nodes[2].engine.status(), GroupStatus::Revoked);
    assert!(world.nodes[2].events.contains(&Event::LocalDeviceRevoked));

    world.copy(0, "after the revocation");
    world.copy(2, "from the revoked device");
    world.settle();
    assert_eq!(world.history(1), ["after the revocation"]);
    assert!(world.history(2).is_empty());
    assert_eq!(
        world.command(2, Command::ClearHistory),
        Err(CommandError::Revoked)
    );
}

#[test]
fn a_device_revoked_while_offline_gets_no_history() {
    let mut world = World::group(3);
    // Device 1 has not heard of the revocation when device 2 connects to it.
    world.disconnect(0, 1);
    world.disconnect(1, 2);
    world.disconnect(0, 2);
    let revoked = world.id(2);
    world.command(0, revoke(revoked)).unwrap();
    world.copy(0, "secret plans");
    world.settle();
    world.connect(0, 1);
    world.settle();
    let sent = world.nodes[1].sent.len();
    world.connect(1, 2);
    world.settle();
    assert!(!world.is_connected(1, 2));
    assert_eq!(world.nodes[1].sent.len(), sent);
    assert!(world.history(2).is_empty());
}

#[test]
fn membership_is_settled_before_any_history_is_sent() {
    let mut world = World::group(2);
    world.copy(0, "secret plans");
    world.settle();
    world.disconnect(0, 1);
    // Device 1 knows of its own revocation, device 0 does not yet.
    let own = world.id(1);
    world.restart(1);
    let records = {
        let ts = LamportTs {
            counter: 50,
            device: own,
        };
        vec![Record::revoke(&key(1), own, ts)]
    };
    let hello = Hello {
        version: 1,
        name: name(1),
        counter: 50,
        cleared_up_to: None,
        history: Vec::new(),
        membership: [0; 32],
    };
    let sent = world.nodes[0].sent.len();
    world.input(0, Input::PeerConnected(own));
    for message in [Message::Hello(hello), Message::MembershipRecords(records)] {
        world.input(0, Input::MessageReceived { from: own, message });
    }
    let after = &world.nodes[0].sent[sent..];
    assert!(matches!(
        after,
        [
            Message::Hello(_),
            Message::MembershipRecords(_),
            Message::Bye { .. }
        ]
    ));
}

#[test]
fn cascading_revocation_removes_introduced_devices() {
    let mut world = World::group(2);
    for (by, device) in [(1, 5), (0, 6)] {
        world.add_member(by, device);
        world.settle();
    }
    let device = world.id(1);
    let cascade = Command::Revoke {
        device,
        cascade: true,
    };
    world.command(0, cascade).unwrap();
    let members: Vec<_> = world.nodes[0].engine.membership().members().collect();
    assert_eq!(members.len(), 2);
    assert!(world.nodes[0].engine.membership().is_revoked(&key(5).id()));
    assert_eq!(
        world.command(0, revoke(device)),
        Err(CommandError::DeviceRevoked)
    );
}

#[test]
fn a_join_in_progress_survives_a_restart() {
    let mut world = World::new(2);
    world.command(0, Command::Init { name: None }).unwrap();
    world.add_member(0, 1);
    let sponsor = world.id(0);
    world.command(1, Command::Join(sponsor.into())).unwrap();
    world.restart(1);
    world.connect(0, 1);
    world.settle();
    assert_eq!(world.nodes[1].engine.status(), GroupStatus::Member);
    assert_eq!(world.nodes[1].engine.persistent_state().joining, None);
}

#[test]
fn joining_requires_having_been_added() {
    let mut world = World::new(2);
    world.command(0, Command::Init { name: None }).unwrap();
    let sponsor = world.id(0);
    world.command(1, Command::Join(sponsor.into())).unwrap();
    // A sponsor that sends records without the new device is not accepted.
    let genesis = world.nodes[0]
        .engine
        .membership()
        .records()
        .cloned()
        .collect();
    world.input(1, Input::PeerConnected(sponsor));
    let hello = Hello {
        version: 1,
        name: name(0),
        counter: 1,
        cleared_up_to: None,
        history: Vec::new(),
        membership: [9; 32],
    };
    for message in [Message::Hello(hello), Message::MembershipRecords(genesis)] {
        let from = sponsor;
        world.input(1, Input::MessageReceived { from, message });
    }
    assert!(matches!(
        world.nodes[1].events[..],
        [Event::JoinFailed { .. }]
    ));
    assert_eq!(
        world.nodes[1].engine.status(),
        GroupStatus::Uninitialized { joining: None }
    );
}

#[test]
fn the_name_of_a_member_stays_what_the_others_know() {
    let mut world = World::new(1);
    world.nodes[0].engine.set_name(name(5));
    assert_eq!(world.nodes[0].engine.name(), &name(5));
    world.command(0, Command::Init { name: None }).unwrap();
    // An attempt to join may end after the device has founded a group.
    world.nodes[0].engine.set_name(name(6));
    assert_eq!(world.nodes[0].engine.name(), &name(5));
}

#[test]
fn commands_are_refused_in_the_wrong_state() {
    let mut world = World::group(2);
    let (own, other) = (world.id(0), world.id(1));
    assert_eq!(
        world.command(0, Command::Init { name: None }),
        Err(CommandError::AlreadyInitialized)
    );
    assert_eq!(
        world.command(0, Command::Join(other.into())),
        Err(CommandError::AlreadyInitialized)
    );
    let add = Command::AddMember {
        device: other.into(),
        name: name(1),
    };
    assert_eq!(world.command(0, add), Err(CommandError::AlreadyMember));
    assert_eq!(
        world.command(0, revoke(key(9).id())),
        Err(CommandError::NotMember)
    );

    let mut fresh = World::new(1);
    assert_eq!(
        fresh.command(0, Command::ClearHistory),
        Err(CommandError::NotInitialized)
    );
    assert_eq!(
        fresh.command(0, Command::Join(own.into())),
        Err(CommandError::SameDevice)
    );
}

#[test]
fn bad_items_are_dropped_one_by_one() {
    let mut world = World::group(2);
    let (sender, stranger) = (world.id(1), key(9).id());
    let item = |counter, device| {
        let ts = LamportTs { counter, device };
        Item::new(ts, ClipText::new(format!("item {counter}")))
    };
    let mut forged = item(21, sender);
    forged.text = ClipText::new("something else");
    let items = vec![
        item(20, sender),
        forged,
        item(22, stranger),
        item(23, sender),
    ];
    world.input(
        0,
        Input::MessageReceived {
            from: sender,
            message: Message::HistoryItems(items),
        },
    );
    assert_eq!(world.history(0), ["item 23", "item 20"]);
    let dropped: Vec<_> = world.nodes[0]
        .events
        .iter()
        .filter_map(|event| match event {
            Event::ItemDropped { error, .. } => Some(*error),
            _ => None,
        })
        .collect();
    assert_eq!(
        dropped,
        [ItemError::HashMismatch, ItemError::OriginNotMember]
    );
}

fn greeting(version: u16) -> Message {
    Message::Hello(Hello {
        version,
        name: name(1),
        counter: 1,
        cleared_up_to: None,
        history: Vec::new(),
        membership: [0; 32],
    })
}

#[test]
fn protocol_violations_end_the_connection() {
    let up_to = LamportTs {
        counter: 1,
        device: key(1).id(),
    };
    // A version that never existed, and anything but a greeting at the very start.
    for message in [greeting(0), Message::ClearHistory { up_to }] {
        let mut world = World::group(2);
        let from = world.id(1);
        world.input(0, Input::PeerConnected(from));
        world.input(0, Input::MessageReceived { from, message });
        world.settle();
        assert!(!world.is_connected(0, 1));
        assert!(matches!(
            world.nodes[0].events.last(),
            Some(Event::ProtocolViolation { .. })
        ));
    }
}

/// The answer is the same as to any other mistake, because older versions know no other.
#[test]
fn a_newer_version_is_named_and_the_connection_ends_as_before() {
    let mut world = World::group(2);
    let from = world.id(1);
    let sent = world.nodes[0].sent.len();
    world.input(0, Input::PeerConnected(from));
    let message = greeting(2);
    world.input(0, Input::MessageReceived { from, message });
    let newer = Event::OtherVersion {
        peer: from,
        gap: VersionGap::Newer,
        address: None,
    };
    assert_eq!(world.nodes[0].events.last(), Some(&newer));
    world.settle();
    let reason = ByeReason::ProtocolError;
    assert!(matches!(
        world.nodes[0].sent[sent..],
        [Message::Hello(_), Message::Bye { reason: given }] if given == reason
    ));
    assert!(!world.is_connected(0, 1));
}

fn at(device: DeviceId, address: &str) -> PeerAddr {
    let address = Some(address.parse().unwrap());
    PeerAddr { device, address }
}

#[test]
fn addresses_stay_with_the_members_they_belong_to() {
    let mut world = World::group(3);
    let ids = [0, 1, 2].map(|n| world.id(n));
    let set = |peer: PeerAddr| Command::SetAddress {
        device: peer.device,
        address: peer.address,
    };
    let sent = world.nodes[0].sent.len();
    let (first, second) = (at(ids[1], "192.0.2.1:1"), at(ids[2], "192.0.2.2:2"));
    for peer in [at(ids[1], "192.0.2.9:9"), first, second] {
        world.command(0, set(peer)).unwrap();
    }
    assert_eq!(world.nodes[0].engine.peer_addrs(), [first, second]);
    world.command(0, set(ids[1].into())).unwrap();
    world.restart(0);
    assert_eq!(world.nodes[0].engine.address_of(&ids[1]), None);
    assert_eq!(world.nodes[0].engine.address_of(&ids[2]), second.address);
    // They are nobody else's business.
    assert_eq!(world.nodes[0].sent.len(), sent);

    for (device, error) in [
        (ids[0], CommandError::SameDevice),
        (key(9).id(), CommandError::NotMember),
    ] {
        let result = world.command(0, set(at(device, "192.0.2.9:9")));
        assert_eq!(result, Err(error));
    }

    world.command(0, revoke(ids[2])).unwrap();
    assert_eq!(world.nodes[0].engine.address_of(&ids[2]), None);
    let after = world.command(0, set(second));
    assert_eq!(after, Err(CommandError::NotMember));
    let state = world.nodes[0].engine.persistent_state();
    assert!(state.addresses.is_empty());
}

#[test]
fn addresses_given_while_adding_and_joining_are_kept() {
    let mut world = World::new(2);
    world.command(0, Command::Init { name: None }).unwrap();
    let member = at(world.id(0), "192.0.2.1:1");
    let newcomer = at(world.id(1), "[2001:db8::2]:2");
    let add = Command::AddMember {
        device: newcomer,
        name: name(1),
    };
    world.command(0, add.clone()).unwrap();
    world.command(1, Command::Join(member)).unwrap();
    assert_eq!(world.nodes[1].engine.peer_addrs(), [member]);
    world.connect(0, 1);
    world.settle();
    assert_eq!(world.nodes[0].engine.peer_addrs(), [newcomer]);
    assert_eq!(world.nodes[1].engine.peer_addrs(), [member]);
    assert_eq!(world.command(0, add), Err(CommandError::AlreadyMember));

    // Joining through somebody else forgets the first one.
    let mut fresh = World::new(1);
    for peer in [member, newcomer] {
        fresh
            .command(0, Command::Join(at(key(8).id(), "192.0.2.8:8")))
            .unwrap();
        let peer = PeerAddr {
            device: key(9).id(),
            ..peer
        };
        fresh.command(0, Command::Join(peer)).unwrap();
        assert_eq!(fresh.nodes[0].engine.peer_addrs(), [peer]);
    }
}

/// Two connected devices whose history is "third", "second", "first".
fn with_history() -> World {
    let mut world = World::group(2);
    for text in ["first", "second", "third"] {
        world.copy(0, text);
        world.settle();
    }
    world
}

fn by_hash(prefix: &str) -> Command {
    Command::Copy(Selection::Hash(prefix.parse().unwrap()))
}

#[test]
fn copying_an_older_entry_makes_it_the_newest_everywhere() {
    let mut world = with_history();
    let (sent, echoed) = (world.sent_items(1), world.sent_items(0));
    world
        .command(1, Command::Copy(Selection::Number(3)))
        .unwrap();
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("first"));
    world.settle();
    for n in 0..2 {
        assert_eq!(world.history(n), ["first", "third", "second"]);
        assert_eq!(world.nodes[n].clipboard.as_deref(), Some("first"));
    }
    assert_eq!(
        world.nodes[0].engine.history().top().unwrap().origin,
        world.id(1)
    );
    // One message, although the clipboard reported the text as well.
    assert_eq!(world.sent_items(1), sent + 1);
    assert_eq!(world.sent_items(0), echoed);
}

#[test]
fn copying_the_newest_entry_only_writes_the_clipboard() {
    let mut world = with_history();
    let state = world.nodes[1].engine.persistent_state();
    let (history, sent) = (
        world.nodes[1].engine.history().clone(),
        world.nodes[1].sent.len(),
    );
    // For instance after copying a picture.
    world.nodes[1].clipboard = None;
    world
        .command(1, Command::Copy(Selection::Number(1)))
        .unwrap();
    world.settle();
    assert_eq!(world.nodes[1].clipboard.as_deref(), Some("third"));
    assert_eq!(world.nodes[1].engine.history(), &history);
    assert_eq!(world.nodes[1].engine.persistent_state(), state);
    assert_eq!(world.nodes[1].sent.len(), sent);
}

#[test]
fn entries_can_be_named_by_their_hash() {
    let mut world = with_history();
    let hash = world.nodes[0].engine.history().items()[1].hash.short();
    world.command(0, by_hash(&hash.to_uppercase())).unwrap();
    world.settle();
    assert_eq!(world.history(1), ["second", "third", "first"]);

    // With 17 texts and 16 digits, two hashes must start with the same one.
    let mut first_digits = Vec::new();
    let texts = (0..17).map(|n| format!("text {n}"));
    let (one, other) = texts
        .map(|text| (ContentHash::of(&text).short().remove(0), text))
        .find_map(|(digit, text)| {
            let known = first_digits.iter().find(|(d, _)| *d == digit).cloned();
            first_digits.push((digit, text.clone()));
            known.map(|(_, before)| (before, (digit, text)))
        })
        .unwrap();
    for text in [&one, &other.1] {
        world.copy(0, text);
        world.settle();
    }
    let before = world.history(0);
    let ambiguous = world.command(0, by_hash(&other.0.to_string()));
    assert_eq!(ambiguous, Err(CommandError::AmbiguousHash));
    assert_eq!(world.history(0), before);
}

#[test]
fn copying_what_does_not_exist_is_an_error() {
    let mut world = with_history();
    for number in [0, 4, usize::MAX] {
        let result = world.command(0, Command::Copy(Selection::Number(number)));
        assert_eq!(result, Err(CommandError::NoSuchNumber(3)));
    }
    let missing = ContentHash::of("missing").short();
    assert_eq!(
        world.command(0, by_hash(&missing)),
        Err(CommandError::NoSuchHash)
    );
    for prefix in ["", "xyz", "abc ", &"a".repeat(65)] {
        assert!(prefix.parse::<HashPrefix>().is_err(), "{prefix:?}");
    }
    let mut stranger = World::new(1);
    let result = stranger.command(0, Command::Copy(Selection::Number(1)));
    assert_eq!(result, Err(CommandError::NotInitialized));
}
