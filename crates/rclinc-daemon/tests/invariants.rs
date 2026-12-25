//! Safety invariants that concern the whole daemon.
//!
//! This test binary installs a global log subscriber at the most detailed
//! level, so it also sees what the network library writes.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

use rclinc_core::{Command, MAX_TEXT_BYTES, Sensitivity};
use support::{MARKER, two_devices};
use tracing::level_filters::LevelFilter;

/// Collects everything that is logged in this process.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture_logs() -> Capture {
    static CAPTURE: OnceLock<Capture> = OnceLock::new();
    CAPTURE
        .get_or_init(|| {
            let capture = Capture::default();
            let writer = capture.clone();
            tracing_subscriber::fmt()
                .with_max_level(LevelFilter::TRACE)
                .with_ansi(false)
                .with_writer(move || writer.clone())
                .init();
            capture
        })
        .clone()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Names and contents of all files below `directory`. A file that cannot be read
/// is a failure, because nobody could tell what is in it.
fn files(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut unreadable = Vec::new();
    collect_files(directory, &mut found, &mut unreadable);
    assert!(unreadable.is_empty(), "cannot read {unreadable:#?}");
    found
}

fn collect_files(
    directory: &Path,
    found: &mut Vec<(String, Vec<u8>)>,
    unreadable: &mut Vec<String>,
) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(&path, found, unreadable);
        } else if path.is_file() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            match fs::read(&path) {
                Ok(content) => found.push((name, content)),
                Err(error) => {
                    let length = fs::metadata(&path).map(|metadata| metadata.len());
                    unreadable.push(format!("{name} ({length:?} bytes): {error:?}"));
                }
            }
        }
    }
}

/// Sends clipboard text along every path it can take. Returns all files the
/// daemons had while running and after their end.
async fn exercise_all_paths() -> Vec<(String, Vec<u8>)> {
    let (mut a, mut b) = two_devices().await;

    let text = |label: &str| format!("{MARKER}{label}");
    a.clipboard.copy(&text("copied"), Sensitivity::NotSensitive);
    b.wait_for_text(&text("copied")).await;
    a.clipboard.copy(&text("secret"), Sensitivity::Sensitive);
    let oversized = MARKER.repeat(MAX_TEXT_BYTES / MARKER.len() + 1);
    a.clipboard.copy(&oversized, Sensitivity::NotSensitive);
    a.clipboard.copy(&text("unchecked"), Sensitivity::Unknown);
    b.wait_for_text(&text("unchecked")).await;
    let push = Command::Push(rclinc_core::ClipText::new(text("pushed")));
    b.command(push).await;
    a.wait_for_text(&text("pushed")).await;
    assert_eq!(a.texts().await.len(), 3);
    assert_eq!(b.texts().await.len(), 3);

    // Restart one side so that the history travels as a whole as well.
    b.stop().await;
    b.start().await;
    b.wait_for_status(|status| status.history == 3).await;
    let running = [files(a.path()), files(b.path())].concat();
    a.command(Command::ClearHistory).await;
    b.wait_for_status(|status| status.history == 0).await;
    tokio::join!(a.stop(), b.stop());

    [running, files(a.path()), files(b.path())].concat()
}

#[tokio::test]
async fn invariant_s1_no_clipboard_text_on_disk() {
    let stored = exercise_all_paths().await;
    for expected in ["identity.key", "state"] {
        assert!(stored.iter().any(|(name, _)| name == expected));
    }
    for (name, content) in &stored {
        assert!(!contains(content, MARKER.as_bytes()), "found in {name}");
    }
}

#[tokio::test]
async fn invariant_s2_no_clipboard_text_in_logs() {
    let logs = capture_logs();
    exercise_all_paths().await;
    let logs = logs.0.lock().unwrap();
    // The capture works and the network library takes part in it.
    assert!(contains(&logs, b"daemon started"));
    assert!(contains(&logs, b"iroh"));
    assert!(contains(&logs, b"writing to the clipboard"));
    assert!(!contains(&logs, MARKER.as_bytes()), "found as text");
    // The same text dumped as a list of byte values.
    let bytes = format!("{:?}", MARKER.as_bytes());
    let bytes = bytes.trim_matches(['[', ']']);
    assert!(!contains(&logs, bytes.as_bytes()), "found as bytes");
}

#[tokio::test]
async fn invariant_s8_private_key_is_not_logged() {
    let logs = capture_logs();
    let (mut a, mut b) = two_devices().await;
    tokio::join!(a.stop(), b.stop());
    let key = fs::read(a.path().join("identity.key")).unwrap();
    assert_eq!(key.len(), 32);
    let hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let list = format!("{key:?}");
    let logs = logs.0.lock().unwrap();
    for (form, needle) in [
        ("raw", key.as_slice()),
        ("hex", hex.as_bytes()),
        ("list", list.trim_matches(['[', ']']).as_bytes()),
    ] {
        assert!(!contains(&logs, needle), "S8: {form} key in the logs");
    }
}

// Only tests need this distinction; the code that sets the mode is portable.
#[cfg(unix)]
#[test]
fn invariant_s8_key_file_is_private() {
    use std::os::unix::fs::PermissionsExt;

    use rclinc_daemon::DataDir;

    let directory = tempfile::tempdir().unwrap();
    let data_dir = DataDir::open(directory.path()).unwrap().unwrap();
    data_dir.load_or_create_key().unwrap();
    let metadata = fs::metadata(directory.path().join("identity.key")).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
}
