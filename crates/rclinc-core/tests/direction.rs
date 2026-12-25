//! What a pause and the direction change, and what they must not change.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_core::{
    ClipText, Command, CommandError, Direction, Input, Message, Pause, Selection, Sensitivity,
};
use support::{MARKER, World, key};

const FOREVER: Command = Command::Pause(Pause { until: None });

/// Everything a user can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Both,
    SendOnly,
    ReceiveOnly,
    /// In spite of the direction.
    Paused(Direction),
}

const MODES: [Mode; 6] = [
    Mode::Both,
    Mode::SendOnly,
    Mode::ReceiveOnly,
    Mode::Paused(Direction::Both),
    Mode::Paused(Direction::SendOnly),
    Mode::Paused(Direction::ReceiveOnly),
];

impl Mode {
    fn sends(self) -> bool {
        matches!(self, Self::Both | Self::SendOnly)
    }

    fn receives(self) -> bool {
        matches!(self, Self::Both | Self::ReceiveOnly)
    }

    fn apply(self, world: &mut World, n: usize) {
        let direction = match self {
            Self::Both => Direction::Both,
            Self::SendOnly => Direction::SendOnly,
            Self::ReceiveOnly => Direction::ReceiveOnly,
            Self::Paused(direction) => direction,
        };
        world.nodes[n].engine.set_direction(direction);
        if matches!(self, Self::Paused(_)) {
            world.command(n, FOREVER).unwrap();
        }
    }
}

/// Three devices in a row. The one in the middle is in the given mode, and the
/// other two only hear from each other through it.
fn row(mode: Mode) -> World {
    let mut world = World::group(3);
    world.copy(0, "before");
    world.settle();
    world.disconnect(0, 2);
    mode.apply(&mut world, 1);
    world
}

fn clipboard(world: &World, n: usize) -> &str {
    world.nodes[n].clipboard.as_deref().unwrap()
}

#[test]
fn local_changes_are_sent_or_ignored() {
    for mode in MODES {
        let mut world = row(mode);
        world.copy(1, "local");
        world.settle();
        let ignored = world.nodes[1].engine.counters().ignored;
        if mode.sends() {
            assert_eq!(world.history(1), ["local", "before"], "{mode:?}");
            assert_eq!(clipboard(&world, 0), "local", "{mode:?}");
            assert_eq!(ignored, 0, "{mode:?}");
        } else {
            assert_eq!(world.history(1), ["before"], "{mode:?}");
            assert_eq!(clipboard(&world, 0), "before", "{mode:?}");
            assert_eq!(ignored, 1, "{mode:?}");
        }
        assert_eq!(world.history(0), world.history(1), "{mode:?}");
    }
}

#[test]
fn received_items_are_merged_and_passed_on_in_every_mode() {
    for mode in MODES {
        let mut world = row(mode);
        world.copy(0, "remote");
        world.settle();
        for n in 0..3 {
            assert_eq!(world.history(n), ["remote", "before"], "{mode:?}");
        }
        assert_eq!(clipboard(&world, 2), "remote", "{mode:?}");
        let expected = if mode.receives() { "remote" } else { "before" };
        assert_eq!(clipboard(&world, 1), expected, "{mode:?}");
        // The report about our own write does not count as a change.
        assert_eq!(world.nodes[1].engine.counters().ignored, 0, "{mode:?}");
    }
}

#[test]
fn push_and_copy_follow_the_mode() {
    for mode in MODES {
        let mut world = row(mode);
        world.copy(0, "newer");
        world.settle();
        let pushed = world.command(1, Command::Push(ClipText::new("pushed")));
        let refused = match mode {
            Mode::Both | Mode::SendOnly => Ok(()),
            Mode::ReceiveOnly => Err(CommandError::ReceiveOnly),
            Mode::Paused(_) => Err(CommandError::Paused),
        };
        assert_eq!(pushed, refused, "{mode:?}");
        world.settle();
        let last = Command::Copy(Selection::Number(world.history(1).len()));
        world.command(1, last).unwrap();
        world.settle();
        assert_eq!(clipboard(&world, 1), "before", "{mode:?}");
        let expected: &[&str] = if mode.sends() {
            &["before", "pushed", "newer"]
        } else {
            &["newer", "before"]
        };
        for n in 0..3 {
            assert_eq!(world.history(n), expected, "{mode:?}");
        }
    }
}

/// Everything that is about membership and clearing, done by both a neighbour and
/// the device in the middle. Returns all messages of all devices and what they know
/// in the end.
fn security_story(mode: Mode) -> (Vec<Vec<Message>>, Vec<String>) {
    let mut world = row(mode);
    let add = |world: &mut World, by: usize, device: usize| {
        world.command(
            by,
            Command::AddMember {
                device: key(device).id().into(),
                name: support::name(device),
            },
        )
    };
    let revoke = |world: &mut World, by: usize, device: usize| {
        let device = key(device).id();
        let cascade = false;
        world.command(by, Command::Revoke { device, cascade })
    };
    for by in [0, 1] {
        add(&mut world, by, 5 + by).unwrap();
        world.settle();
        revoke(&mut world, by, 5 + by).unwrap();
        world.settle();
        world.copy(0, &format!("text {by}"));
        world.settle();
        world.command(by, Command::ClearHistory).unwrap();
        world.settle();
        // Also through a new connection.
        world.disconnect(1, 2);
        world.copy(0, &format!("while away {by}"));
        world.settle();
        world.command(by, Command::ClearHistory).unwrap();
        add(&mut world, by, 7 + by).unwrap();
        world.connect(1, 2);
        world.settle();
    }
    revoke(&mut world, 0, 2).unwrap();
    world.settle();
    let knowledge = |engine: &rclinc_core::Engine| {
        let records: Vec<_> = engine.membership().records().collect();
        let history = engine.history();
        format!("{:?} {records:?} {history:?}", engine.status())
    };
    let nodes = world.nodes.into_iter();
    let (sent, engines): (Vec<_>, Vec<_>) = nodes.map(|node| (node.sent, node.engine)).unzip();
    (sent, engines.iter().map(knowledge).collect())
}

#[test]
fn invariant_s16_pause_and_direction_change_nothing_about_membership_and_clearing() {
    let expected = security_story(Mode::Both);
    assert!(expected.1[2].starts_with("Revoked"), "{}", expected.1[2]);
    for mode in MODES {
        assert!(security_story(mode) == expected, "{mode:?}");
    }
}

#[test]
fn invariant_s17_local_texts_stay_here_while_paused_or_receive_only() {
    for mode in MODES.into_iter().filter(|mode| !mode.sends()) {
        let mut world = row(mode);
        let secret = format!("{MARKER}private");
        for sensitivity in [
            Sensitivity::NotSensitive,
            Sensitivity::Unknown,
            Sensitivity::Sensitive,
        ] {
            let text = ClipText::new(secret.as_str());
            world.input(1, Input::ClipboardChanged { text, sensitivity });
        }
        assert_eq!(world.nodes[1].engine.counters().ignored, 3, "{mode:?}");
        // Not even later: after the pause, after a reconnect, after a restart.
        world.command(1, Command::Resume).unwrap();
        world.nodes[1].engine.set_direction(Direction::Both);
        world.settle();
        world.disconnect(0, 1);
        world.connect(0, 1);
        world.settle();
        world.copy(1, "after");
        world.settle();
        for n in 0..3 {
            assert_eq!(world.history(n), ["after", "before"], "{mode:?}");
            let sent = format!(
                "{:?}",
                world.nodes[n].sent.iter().map(texts_of).collect::<Vec<_>>()
            );
            assert!(!sent.contains(&secret), "{mode:?}");
        }
    }
}

fn texts_of(message: &Message) -> Vec<String> {
    let items = match message {
        Message::ItemPush(item) => std::slice::from_ref(item),
        Message::HistoryItems(items) => items,
        _ => &[],
    };
    items
        .iter()
        .map(|item| item.text.as_str().to_owned())
        .collect()
}

#[test]
fn a_pause_survives_a_restart_and_ends_only_when_asked() {
    let mut world = World::group(2);
    world.command(0, FOREVER).unwrap();
    world.restart(0);
    world.connect(0, 1);
    world.input(0, Input::TimeIs(u64::MAX));
    assert_eq!(world.nodes[0].engine.pause(), Some(Pause { until: None }));

    // What arrived during the pause is not written afterwards.
    world.copy(1, "during the pause");
    world.settle();
    world.command(0, Command::Resume).unwrap();
    world.settle();
    assert_eq!(world.nodes[0].engine.pause(), None);
    assert_eq!(world.nodes[0].clipboard, None);
    assert_eq!(world.history(0), ["during the pause"]);
    world.restart(0);
    assert_eq!(world.nodes[0].engine.pause(), None);

    world.connect(0, 1);
    world.copy(1, "afterwards");
    world.settle();
    assert_eq!(clipboard(&world, 0), "afterwards");
}

#[test]
fn a_pause_can_end_by_itself() {
    let mut world = World::group(2);
    let until = |time| Command::Pause(Pause { until: Some(time) });
    world.command(0, until(1_000)).unwrap();
    // The last command counts.
    world.command(0, until(2_000)).unwrap();
    world.input(0, Input::TimeIs(1_999));
    world.copy(0, "ignored");
    world.settle();
    world.restart(0);
    world.input(0, Input::TimeIs(1_999));
    assert!(world.nodes[0].engine.pause().is_some());
    world.input(0, Input::TimeIs(2_000));
    assert_eq!(world.nodes[0].engine.pause(), None);
    world.restart(0);
    assert_eq!(world.nodes[0].engine.pause(), None);

    world.connect(0, 1);
    world.copy(0, "sent");
    world.settle();
    assert_eq!(world.history(1), ["sent"]);
}
