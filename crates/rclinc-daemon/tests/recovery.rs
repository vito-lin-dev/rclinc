//! Getting a group back to work after a member used up the logical clock.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::fs;

use rclinc_core::{ClipText, Command, PersistentState, Sensitivity};
use rclinc_daemon::{
    DataDir,
    control::{Request, Response},
};
use rclinc_net::MemoryLookup;
use support::{Device, MARKER, eventually, pair_manually, two_devices};

fn push(text: &str) -> Request {
    Request::Command(Command::Push(ClipText::new(text)))
}

/// Follows the steps in the README on two devices.
#[tokio::test]
async fn a_new_group_works_after_the_clock_was_used_up() {
    let (mut a, mut b) = two_devices().await;
    let old_id = a.id().await;
    a.stop().await;
    {
        let data_dir = DataDir::open(a.path()).unwrap().unwrap();
        let key = data_dir.load_or_create_key().unwrap();
        let state = PersistentState {
            counter: u64::MAX,
            ..data_dir.load_state(&key).unwrap()
        };
        data_dir.save_state(&state).unwrap();
    }
    a.start().await;

    // It spreads to the other member, and neither can do anything about it.
    let clear = || Request::Command(Command::ClearHistory);
    let is_stuck = async || matches!(b.request(clear()).await, Response::Failed(_));
    eventually(is_stuck).await;
    for request in [push("a"), clear()] {
        let response = a.request(request).await;
        assert!(matches!(&response, Response::Failed(why) if why.contains("clock")));
    }
    a.clipboard.copy("dropped", Sensitivity::NotSensitive);
    a.wait_for_status(|status| status.dropped_clock_exhausted == 1)
        .await;

    // Stop every daemon, delete key and state everywhere, start again.
    for device in [&mut a, &mut b] {
        device.stop().await;
        for file in ["identity.key", "state"] {
            fs::remove_file(device.path().join(file)).unwrap();
        }
        device.start().await;
    }
    assert_ne!(a.id().await, old_id);
    a.command(Command::Init { name: None }).await;
    pair_manually(&a, &b, "device b").await;
    let text = format!("{MARKER}recovered");
    b.clipboard.copy(&text, Sensitivity::NotSensitive);
    a.wait_for_text(&text).await;
    tokio::join!(a.stop(), b.stop());
}

/// The first version did not let records advance the clock. States it left
/// behind must not lead to timestamps older than the records in them.
#[tokio::test]
async fn an_old_state_catches_up_with_its_own_records() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    device.command(Command::Init { name: None }).await;
    device.stop().await;
    {
        let data_dir = DataDir::open(device.path()).unwrap().unwrap();
        let key = data_dir.load_or_create_key().unwrap();
        let mut state = data_dir.load_state(&key).unwrap();
        assert_eq!(state.counter, 1);
        state.counter = 0;
        data_dir.save_state(&state).unwrap();
    }
    device.start().await;
    let response = device.request(push("next")).await;
    assert_eq!(response, Response::Done);
    assert_eq!(device.history().await[0].ts.counter, 2);
    device.stop().await;
}
