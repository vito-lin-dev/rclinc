//! Checks against the clipboard of the machine the tests run on.
//!
//! Everything here is ignored by default and additionally needs
//! `RCLINC_REAL_CLIPBOARD=1`, because it replaces the user's clipboard. The CI runs
//! it on machines without a user:
//!
//! ```text
//! RCLINC_REAL_CLIPBOARD=1 cargo test -p rclinc-clipboard --test real_clipboard -- --ignored
//! ```
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use rclinc_clipboard::{
    BackendOptions, ClipboardBackend, ClipboardChange, Health, OnChange, open,
    testing::{Copied, Marking, copy},
};
use rclinc_core::{ClipText, Sensitivity};

const PATIENCE: Duration = Duration::from_secs(10);

/// The backend this platform has to end up with. Anything else would mean that the
/// test does not look at the real clipboard.
const EXPECTED: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(windows) {
    "windows"
} else {
    "x11"
};

/// The other desktops that Linux can have say so, see `scripts/on-desktop.sh`.
fn expected() -> String {
    std::env::var("RCLINC_EXPECTED_BACKEND").unwrap_or_else(|_| EXPECTED.to_owned())
}

struct Clipboard {
    backend: Box<dyn ClipboardBackend>,
    reports: Receiver<ClipboardChange>,
    /// There is one clipboard for all tests.
    _turn: MutexGuard<'static, ()>,
}

/// Opens the real clipboard, or returns `None` if that is not allowed.
fn real_clipboard() -> Option<Clipboard> {
    static TURN: Mutex<()> = Mutex::new(());
    if std::env::var("RCLINC_REAL_CLIPBOARD").as_deref() != Ok("1") {
        eprintln!("skipped: RCLINC_REAL_CLIPBOARD is not set to 1");
        return None;
    }
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (sender, reports) = channel();
    let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
        let _ = sender.send(change);
    });
    // On GNOME, the name on the bus may still belong to the backend of the test before.
    let give_up = Instant::now() + PATIENCE;
    let (backend, status) = loop {
        let backend = open(&BackendOptions::default(), &on_change);
        let status = backend.status();
        if status.health == Health::Good || Instant::now() >= give_up {
            break (backend, status);
        }
    };
    println!("backend: {status:?}");
    assert_eq!(
        (status.name, status.health),
        (expected().as_str(), Health::Good)
    );
    Some(Clipboard {
        backend,
        reports,
        _turn: turn,
    })
}

/// Another program copies a text and goes on running, like most programs of a user. If it ended
/// with the test, GNOME would put its text back, which can replace what the next test copies.
fn copy_and_stay(text: &str, marking: Marking) {
    static PROGRAMS: Mutex<Vec<Copied>> = Mutex::new(Vec::new());
    let program = copy(text, marking).unwrap();
    let mut programs = PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner);
    programs.push(program);
}

impl Clipboard {
    fn next(&self) -> ClipboardChange {
        let report = self.reports.recv_timeout(PATIENCE);
        report.unwrap_or_else(|_| panic!("no report; {:?}", self.backend.status()))
    }
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_written_text_is_reported_back() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let text = "RCLINC_TEST_MARKER_真實剪貼簿";
    clipboard.backend.write(&ClipText::new(text)).unwrap();
    assert_eq!(clipboard.next().text.as_str(), text);
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_text_marked_by_another_program_is_sensitive() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    copy_and_stay("RCLINC_TEST_MARKER_marked", Marking::Sensitive);
    let change = clipboard.next();
    assert_eq!(change.sensitivity, Sensitivity::Sensitive);
    assert_eq!(change.text.as_str(), "", "it was not even read");
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_text_without_a_mark_is_not_sensitive() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let text = "RCLINC_TEST_MARKER_from another program, 不帶標記";
    copy_and_stay(text, Marking::None);
    let change = clipboard.next();
    assert_eq!(change.sensitivity, Sensitivity::NotSensitive);
    assert_eq!(change.text.as_str(), text);
}

/// GNOME Shell keeps the text of a program that ends, but not what the program said about it.
// Ignored: needs a graphical session and overwrites the real clipboard.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_password_stays_sensitive_after_its_program_has_ended() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    for marking in [Marking::Sensitive, Marking::None] {
        let copied = copy("RCLINC_TEST_MARKER_from a program that ends", marking).unwrap();
        let is_sensitive = clipboard.next().sensitivity == Sensitivity::Sensitive;
        assert_eq!(is_sensitive, marking == Marking::Sensitive);
        drop(copied);
        let late = clipboard.reports.recv_timeout(Duration::from_secs(2));
        assert!(late.is_err(), "{late:?} for {marking:?}");
    }
}

// Ignored: needs an X server and overwrites the real clipboard.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_text_whose_formats_stay_hidden_is_unchecked() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let text = "RCLINC_TEST_MARKER_hidden";
    let _copied = copy(text, Marking::FormatsHidden).unwrap();
    let change = clipboard.next();
    assert_eq!(change.sensitivity, Sensitivity::Unknown);
    assert_eq!(change.text.as_str(), text);
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[cfg(windows)]
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_program_that_copies_in_two_steps_is_not_disturbed() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    for round in 0..5 {
        let text = format!("RCLINC_TEST_MARKER_two steps {round}");
        rclinc_clipboard::testing::copy_in_two_steps(&text).unwrap();
        assert_eq!(clipboard.next().text.as_str(), text, "reported once");
    }
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[cfg(windows)]
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_change_is_reported_before_what_was_asked_for_after_it() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let _copied = copy("RCLINC_TEST_MARKER_first", Marking::None).unwrap();
    let (sender, settled) = channel();
    let done = Box::new(move || sender.send(()).unwrap());
    clipboard.backend.settle(done);
    settled.recv_timeout(PATIENCE).unwrap();
    let change = clipboard.reports.try_recv().unwrap();
    assert_eq!(change.text.as_str(), "RCLINC_TEST_MARKER_first");

    let _copied = copy("RCLINC_TEST_MARKER_second", Marking::None).unwrap();
    let own = ClipText::new("RCLINC_TEST_MARKER_third");
    clipboard.backend.write(&own).unwrap();
    assert_eq!(clipboard.next().text.as_str(), "RCLINC_TEST_MARKER_second");
    assert_eq!(clipboard.next().text, own);
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[cfg(windows)]
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn line_breaks_become_those_of_windows_and_back() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let remote = "RCLINC_TEST_MARKER_1\n2\r\n3\r4";
    let on_windows = "RCLINC_TEST_MARKER_1\r\n2\r\n3\r4";
    clipboard.backend.write(&ClipText::new(remote)).unwrap();
    assert_eq!(clipboard.next().text.as_str(), remote);
    assert_eq!(rclinc_clipboard::testing::paste().unwrap(), on_windows);

    // Something puts the same content there once more, for example a clipboard manager.
    let _copied = copy(on_windows, Marking::None).unwrap();
    assert_eq!(clipboard.next().text.as_str(), remote, "still that text");

    let _copied = copy("RCLINC_TEST_MARKER_a\r\nb", Marking::None).unwrap();
    assert_eq!(clipboard.next().text.as_str(), "RCLINC_TEST_MARKER_a\nb");
}
