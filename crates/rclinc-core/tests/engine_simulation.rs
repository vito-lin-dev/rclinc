//! Convergence of several engines under arbitrary scheduling.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use proptest::prelude::*;
use rclinc_core::Command;
use support::{World, key, name};

const DEVICES: usize = 3;

/// Things that happen to a running group.
#[derive(Debug, Clone)]
enum Happening {
    Copy {
        device: usize,
        text: u8,
    },
    Clear {
        device: usize,
    },
    Cut {
        a: usize,
        b: usize,
    },
    Connect {
        a: usize,
        b: usize,
    },
    Restart {
        device: usize,
    },
    /// A member adds or revokes one of a few devices that never connect.
    AddStranger {
        by: usize,
        stranger: usize,
    },
    RevokeStranger {
        by: usize,
        stranger: usize,
    },
    /// Let some messages and clipboard reports through, in arbitrary order.
    Progress(Vec<u8>),
}

fn happening(with_clear: bool) -> impl Strategy<Value = Happening> {
    let device = 0..DEVICES;
    let stranger = DEVICES..DEVICES + 3;
    prop_oneof![
        6 => (device.clone(), 0u8..14).prop_map(|(device, text)| Happening::Copy { device, text }),
        u32::from(with_clear) => device.clone().prop_map(|device| Happening::Clear { device }),
        2 => (device.clone(), device.clone()).prop_map(|(a, b)| Happening::Cut { a, b }),
        3 => (device.clone(), device.clone()).prop_map(|(a, b)| Happening::Connect { a, b }),
        1 => device.clone().prop_map(|device| Happening::Restart { device }),
        1 => (device.clone(), stranger.clone())
            .prop_map(|(by, stranger)| Happening::AddStranger { by, stranger }),
        1 => (device, stranger)
            .prop_map(|(by, stranger)| Happening::RevokeStranger { by, stranger }),
        8 => prop::collection::vec(any::<u8>(), 0..12).prop_map(Happening::Progress),
    ]
}

fn play(happenings: Vec<Happening>) -> World {
    let mut world = World::group(DEVICES);
    for happening in happenings {
        match happening {
            Happening::Copy { device, text } => world.copy(device, &format!("text {text}")),
            Happening::Clear { device } => world.command(device, Command::ClearHistory).unwrap(),
            Happening::Cut { a, b } => world.disconnect(a, b),
            Happening::Connect { a, b } => world.connect(a, b),
            Happening::Restart { device } => world.restart(device),
            // Both fail harmlessly if the device was added or revoked before.
            Happening::AddStranger { by, stranger } => {
                let (device, name) = (key(stranger).id(), name(stranger));
                let _ = world.command(
                    by,
                    Command::AddMember {
                        device: device.into(),
                        name,
                    },
                );
            }
            Happening::RevokeStranger { by, stranger } => {
                let device = key(stranger).id();
                let _ = world.command(
                    by,
                    Command::Revoke {
                        device,
                        cascade: false,
                    },
                );
            }
            Happening::Progress(choices) => {
                for choice in choices {
                    world.step(usize::from(choice));
                }
            }
        }
    }
    world.connect_all();
    world.settle();
    world
}

fn assert_converged(world: &World) -> Result<(), TestCaseError> {
    let first = &world.nodes[0].engine;
    for node in &world.nodes[1..] {
        prop_assert_eq!(first.history(), node.engine.history());
        prop_assert_eq!(first.membership(), node.engine.membership());
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn engines_converge_under_any_schedule(
        happenings in prop::collection::vec(happening(true), 0..40),
    ) {
        assert_converged(&play(happenings))?;
    }

    /// Without clears the clipboards agree as well, because the newest item is
    /// then always the text copied last.
    #[test]
    fn clipboards_converge_on_the_newest_item(
        happenings in prop::collection::vec(happening(false), 0..40),
        last in 0..DEVICES,
    ) {
        let mut world = play(happenings);
        world.copy(last, "the last word");
        world.settle();
        assert_converged(&world)?;
        for node in &world.nodes {
            prop_assert_eq!(node.clipboard.as_deref(), Some("the last word"));
        }
    }
}

proptest! {
    /// Members that only share a common neighbour still see each other's
    /// items, clears and membership changes.
    #[test]
    fn a_chain_of_devices_converges(
        copies in prop::collection::vec((0..DEVICES, 0u8..14), 1..15),
        choices in prop::collection::vec(any::<u8>(), 0..60),
    ) {
        let mut world = World::group(DEVICES);
        world.disconnect(0, 2);
        let mut choices = choices.into_iter();
        for (device, text) in copies {
            world.copy(device, &format!("text {text}"));
            for choice in choices.by_ref().take(4) {
                world.step(usize::from(choice));
            }
        }
        world.settle();
        prop_assert!(!world.is_connected(0, 2));
        assert_converged(&world)?;
    }
}
