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
    testing::{Copied, Marking, copy},
};
use rclinc_core::{ClipText, Sensitivity};

const ENOUGH: Duration = Duration::from_millis(500);

type Reports = Receiver<ClipboardChange>;

fn open_well() -> (Box<dyn ClipboardBackend>, Reports) {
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

/// What a report says, in short.
fn show(change: &ClipboardChange) -> String {
    match change.sensitivity {
        Sensitivity::Sensitive => "(sensitive)".to_owned(),
        _ => change.text.as_str().to_owned(),
    }
}

/// Waits for this report. If it does not come, says what came instead, whether it was only late,
/// and what others would paste.
fn expect(reports: &Reports, wanted: &str, when: &str) -> bool {
    let start = Instant::now();
    let mut others = Vec::new();
    while let Ok(change) = reports.recv_timeout((start + ENOUGH).duration_since(Instant::now())) {
        let found = show(&change);
        if found == wanted {
            return true;
        }
        others.push((found, start.elapsed()));
    }
    let mut xclip = Command::new("timeout");
    xclip.args(["2", "xclip", "-selection", "clipboard", "-o"]);
    let pasted = String::from_utf8_lossy(&xclip.output().unwrap().stdout).into_owned();
    let mut formats = Command::new("timeout");
    formats.args([
        "2",
        "xclip",
        "-selection",
        "clipboard",
        "-o",
        "-t",
        "TARGETS",
    ]);
    let formats = String::from_utf8_lossy(&formats.output().unwrap().stdout).replace('\n', " ");
    let late = reports.recv_timeout(Duration::from_secs(6));
    let late = late.ok().map(|change| (show(&change), start.elapsed()));
    println!(
        "MISSING {wanted:?} {when}: came {others:?}, late {late:?}, pasting gives {pasted:?}, \
         formats {formats}"
    );
    false
}

/// One program ends, and another one copies after a certain time. rclinc runs all the time.
#[test]
#[ignore = "only for the CI"]
fn a_program_ends_before() {
    let (_backend, reports) = open_well();
    // It goes on running until the next one has copied something.
    let mut last: Option<Copied> = None;
    for delay in [0, 1, 2, 3, 4, 6, 8, 10, 12, 15, 25, 50] {
        let mut lost = 0;
        for round in 0..60 {
            let old = format!("old {delay}/{round}");
            let before = copy(&old, Marking::None).unwrap();
            expect(&reports, &old, "while the one before is running");
            drop(last.take());
            sleep(Duration::from_millis(20));
            reports.try_iter().count();
            drop(before);
            let end = Instant::now() + Duration::from_millis(delay);
            while Instant::now() < end {
                std::hint::spin_loop();
            }
            last = Some(copy("new", Marking::Sensitive).unwrap());
            if !expect(&reports, "(sensitive)", "after another program has ended") {
                lost += 1;
            }
            sleep(Duration::from_millis(20));
            reports.try_iter().count();
        }
        println!("RESULT ended {delay} ms before: {lost} of 60 lost");
    }
}

/// One program ends, and rclinc itself writes a text right then.
#[test]
#[ignore = "only for the CI"]
fn rclinc_writes_when_a_program_has_ended() {
    let (backend, reports) = open_well();
    for marking in [Marking::Sensitive, Marking::None] {
        for delay in [0, 200, 1000, 3000] {
            let mut lost = 0;
            for round in 0..200 {
                let other = format!("other {round}");
                let program = copy(&other, marking).unwrap();
                let wanted = match marking {
                    Marking::Sensitive => "(sensitive)",
                    _ => &other,
                };
                expect(&reports, wanted, "before the program ends");
                drop(program);
                let end = Instant::now() + Duration::from_micros(delay);
                while Instant::now() < end {
                    std::hint::spin_loop();
                }
                let own = format!("own {round}");
                backend.write(&ClipText::new(own.as_str())).unwrap();
                if !expect(&reports, &own, "written by rclinc") {
                    lost += 1;
                }
                sleep(Duration::from_millis(5));
                reports.try_iter().count();
            }
            println!("RESULT {marking:?} ended {delay} us before our write: {lost} of 200 lost");
        }
    }
}

/// rclinc has just started, and the program before goes on running.
#[test]
#[ignore = "only for the CI"]
fn rclinc_has_just_started() {
    let mut lost = 0;
    for _ in 0..300 {
        let _before = copy("old", Marking::None).unwrap();
        sleep(Duration::from_millis(20));
        let (_backend, reports) = open_well();
        let _after = copy("new", Marking::Sensitive).unwrap();
        if !expect(&reports, "(sensitive)", "right after the start") {
            lost += 1;
        }
    }
    println!("RESULT just started: {lost} of 300 lost");
}
