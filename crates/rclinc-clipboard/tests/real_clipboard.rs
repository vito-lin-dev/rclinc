//! Checks against the clipboard of the machine the tests run on.
//!
//! Everything here is ignored by default and additionally needs
//! `RCLINC_REAL_CLIPBOARD=1`, because it replaces the user's clipboard:
//!
//! ```text
//! RCLINC_REAL_CLIPBOARD=1 cargo test -p rclinc-clipboard --test real_clipboard -- --ignored
//! ```
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    sync::{Arc, mpsc::channel},
    time::Duration,
};

use rclinc_clipboard::{BackendOptions, ClipboardChange, OnChange, open};
use rclinc_core::ClipText;

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_written_text_is_reported_back() {
    if std::env::var("RCLINC_REAL_CLIPBOARD").as_deref() != Ok("1") {
        eprintln!("skipped: RCLINC_REAL_CLIPBOARD is not set to 1");
        return;
    }
    let (sender, reports) = channel();
    let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
        let _ = sender.send(change);
    });
    let backend = open(&BackendOptions::default(), &on_change);
    println!("backend: {:?}", backend.status());
    let text = "RCLINC_TEST_MARKER_真實剪貼簿";
    backend.write(&ClipText::new(text)).unwrap();
    let report = reports.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(report.text.as_str(), text);
}
