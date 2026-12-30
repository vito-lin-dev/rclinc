//! Devices with rclinc 0.1 must not notice that there is a second version of the protocol.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use rclinc_core::{Command, Pause};
use sha2::{Digest, Sha256};
use support::World;

/// Everything a group of three can say, with device 0 in the middle.
fn story(world: &mut World) {
    world.disconnect(1, 2);
    for (device, text) in [(0, "first"), (1, "second"), (2, "third"), (1, "second")] {
        world.copy(device, text);
        world.settle();
    }
    // Histories are compared after a connection was lost.
    world.disconnect(0, 1);
    for n in 0..11 {
        world.copy(2, &format!("while away {n}"));
        world.settle();
    }
    world.copy(1, "alone");
    world.settle();
    world.connect(0, 1);
    world.settle();

    world.command(1, Command::ClearHistory).unwrap();
    world.settle();
    let pause = Pause { until: None };
    world.command(0, Command::Pause(pause)).unwrap();
    world.copy(0, "not sent");
    world.copy(1, "during the pause");
    world.settle();
    world.command(0, Command::Resume).unwrap();

    world.add_member(0, 7);
    world.settle();
    let revoke = |device| Command::Revoke {
        device,
        cascade: false,
    };
    let device = support::key(7).id();
    world.command(1, revoke(device)).unwrap();
    world.settle();
    let device = world.id(2);
    world.command(0, revoke(device)).unwrap();
    world.settle();
    world.copy(0, "the end");
    world.settle();
}

/// Digest of everything that was sent in the first version, by device and in order.
fn digest(world: &World) -> String {
    let mut digest = Sha256::new();
    let mut frames = 0;
    for node in &world.nodes {
        for message in &node.sent {
            digest.update(message.to_frame().unwrap().as_slice());
            frames += 1;
        }
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{frames} {digest}")
}

/// The same story, played by the source code of version 0.1.1.
const PLAYED_BY_0_1_1: &str = "53 ea94749d6f44250d5e431af4f9fcba3b11ccc56ddfa1c04c6ed5b6c786dc49af";

#[test]
fn invariant_s30_old_devices_get_the_same_bytes_as_from_0_1_1() {
    let mut old = World::group(3);
    story(&mut old);
    assert_eq!(digest(&old), PLAYED_BY_0_1_1);

    // Now with a new device that talks to all of the old ones.
    let mut mixed = World::group_with(&[true, false, false]);
    story(&mut mixed);
    assert_eq!(digest(&mixed), PLAYED_BY_0_1_1);
    assert!(mixed.nodes.iter().all(|node| node.sent_v2.is_empty()));
}
