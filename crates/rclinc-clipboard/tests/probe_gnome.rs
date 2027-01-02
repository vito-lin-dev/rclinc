//! Measures when a copy gets lost on GNOME. Only for a short time in this repository.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    process::Command,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use rclinc_clipboard::{
    BackendOptions, ClipboardBackend, ClipboardChange, Health, open,
    testing::{Marking, copy},
};
use rclinc_core::Sensitivity;

const ENOUGH: Duration = Duration::from_millis(500);

fn open_well() -> (Box<dyn ClipboardBackend>, Receiver<ClipboardChange>) {
    let give_up = Instant::now() + Duration::from_secs(10);
    loop {
        let (sender, reports) = channel();
        let on_change = Arc::new(move |change| {
            let _ = sender.send(change);
        });
        let backend = open(&BackendOptions::default(), &(on_change as _));
        let status = backend.status();
        if status.name == "gnome" && status.health == Health::Good {
            return (backend, reports);
        }
        assert!(Instant::now() < give_up, "{status:?}");
    }
}

fn is_reported(reports: &Receiver<ClipboardChange>) -> bool {
    let end = Instant::now() + ENOUGH;
    while let Ok(change) = reports.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if change.sensitivity == Sensitivity::Sensitive {
            return true;
        }
    }
    false
}

/// What other programs would paste.
fn pasted() -> String {
    let mut xclip = Command::new("timeout");
    xclip.args(["2", "xclip", "-selection", "clipboard", "-o"]);
    String::from_utf8_lossy(&xclip.output().unwrap().stdout).into_owned()
}

/// One program ends, and another one copies after a certain time. rclinc runs all the time.
#[test]
#[ignore = "only for the CI"]
fn a_program_ends_before() {
    let (_backend, reports) = open_well();
    // It goes on running until the next one has copied something.
    let mut last = None;
    for delay in [
        0, 1000, 2000, 3000, 4000, 6000, 8000, 10_000, 12_000, 15_000, 25_000, 50_000,
    ] {
        let delay = Duration::from_micros(delay);
        let (mut lost, mut old, mut new) = (0, 0, 0);
        for _ in 0..100 {
            let before = copy("old", Marking::None).unwrap();
            reports.recv_timeout(ENOUGH).unwrap();
            drop(last.take());
            sleep(Duration::from_millis(20));
            drop(before);
            let end = Instant::now() + delay;
            while Instant::now() < end {
                std::hint::spin_loop();
            }
            last = Some(copy("new", Marking::Sensitive).unwrap());
            if !is_reported(&reports) {
                lost += 1;
                match pasted().as_str() {
                    "old" => old += 1,
                    "new" => new += 1,
                    other => println!("neither: {other:?}"),
                }
            }
            sleep(Duration::from_millis(20));
            reports.try_iter().count();
        }
        println!("ended {delay:?} before: {lost} of 100 lost; pasting gives old {old}, new {new}");
    }
}

/// rclinc has just started, and the program before goes on running.
#[test]
#[ignore = "only for the CI"]
fn rclinc_has_just_started() {
    let (mut lost, mut old, mut new) = (0, 0, 0);
    for _ in 0..300 {
        let _before = copy("old", Marking::None).unwrap();
        sleep(Duration::from_millis(20));
        let (_backend, reports) = open_well();
        let _after = copy("new", Marking::Sensitive).unwrap();
        if !is_reported(&reports) {
            lost += 1;
            match pasted().as_str() {
                "old" => old += 1,
                "new" => new += 1,
                other => println!("neither: {other:?}"),
            }
        }
    }
    println!("just started: {lost} of 300 lost; pasting gives old {old}, new {new}");
}
