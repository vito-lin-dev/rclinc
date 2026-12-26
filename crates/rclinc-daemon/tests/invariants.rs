//! Safety invariants that concern the whole daemon.
//!
//! This test binary installs the log of the program with the most detailed
//! setting a user can choose, so it also sees what the network library writes.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

use rclinc_core::{Command, MAX_TEXT_BYTES, Sensitivity};
use rclinc_daemon::logging::LogSettings;
use support::{MARKER, two_devices};
use tracing_subscriber::util::SubscriberInitExt;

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
            let most_detailed = LogSettings {
                rules: Some("trace".to_owned()),
                debug_dependencies: true,
            };
            let log = most_detailed.subscriber(move || writer.clone(), false, None);
            log.init();
            capture
        })
        .clone()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// The file a running daemon keeps locked.
const LOCK_FILE: &str = "lock";

/// Names and contents of all files below `directory`, which no daemon uses any
/// more. A file that cannot be read is a failure, because nobody could tell what
/// is in it.
fn files(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut unreadable = Vec::new();
    collect_files(directory, &mut found, &mut unreadable);
    assert!(unreadable.is_empty(), "cannot read {unreadable:#?}");
    found
}

/// The same while a daemon runs. On Windows nobody can read its lock file then,
/// so here the length proves that nothing is in it. [`files`] reads it once the
/// daemon has stopped. Every other file has to be readable.
fn files_in_use(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut unreadable = Vec::new();
    collect_files(directory, &mut found, &mut unreadable);
    let length = fs::metadata(directory.join(LOCK_FILE)).unwrap().len();
    assert_eq!(length, 0, "something is in the lock file");
    unreadable.retain(|(name, _)| name != LOCK_FILE);
    assert!(unreadable.is_empty(), "cannot read {unreadable:#?}");
    found
}

fn collect_files(
    directory: &Path,
    found: &mut Vec<(String, Vec<u8>)>,
    unreadable: &mut Vec<(String, String)>,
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
                    unreadable.push((name, format!("{length:?} bytes: {error:?}")));
                }
            }
        }
    }
}

/// Sends clipboard text along every path it can take. Returns all files the
/// daemons had while running, after stopping with a full history, and at the end.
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

    // Restart each side so that the history travels as a whole as well.
    let running = [files_in_use(a.path()), files_in_use(b.path())].concat();
    b.stop().await;
    let mut stopped = files(b.path());
    b.start().await;
    b.wait_for_status(|status| status.history == 3).await;
    a.stop().await;
    stopped.extend(files(a.path()));
    a.start().await;
    a.wait_for_status(|status| status.history == 3).await;
    b.wait_for_status(|status| status.online == 1).await;
    let restarted = [files_in_use(a.path()), files_in_use(b.path())].concat();
    a.command(Command::ClearHistory).await;
    b.wait_for_status(|status| status.history == 0).await;
    tokio::join!(a.stop(), b.stop());

    let end = [files(a.path()), files(b.path())].concat();
    [running, stopped, restarted, end].concat()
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
    assert!(contains(&logs, b"DEBUG iroh"));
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

// The counterpart for Windows, where the list of who may access a file counts.
#[cfg(windows)]
#[test]
fn invariant_s8_key_file_is_private_on_windows() {
    use std::{fs::File, process::Command};

    use rclinc_clipboard::platform::access::AccessList;
    use rclinc_daemon::DataDir;

    /// The group of all users.
    const USERS: &str = "S-1-5-32-545";

    let directory = tempfile::tempdir().unwrap();
    // Whatever is created in here can be read by all users, unless it says otherwise.
    let mut grant = Command::new("icacls");
    grant.arg(directory.path());
    grant.args(["/grant", &format!("*{USERS}:(OI)(CI)R")]);
    let output = grant.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let list_of = |name: &str| {
        let file = File::open(directory.path().join(name)).unwrap();
        let list = AccessList::of(&file).unwrap();
        println!("{name}: {list:?}");
        list
    };
    fs::write(directory.path().join("ordinary"), "").unwrap();
    let ordinary = list_of("ordinary");
    assert!(ordinary.entries.contains(&(true, USERS.to_owned())));
    assert!(!ordinary.is_private().unwrap());

    let data_dir = DataDir::open(directory.path()).unwrap().unwrap();
    let key = data_dir.load_or_create_key().unwrap();
    assert!(list_of("identity.key").is_private().unwrap());
    // Replacing a file must not bring the inherited list back.
    let state = data_dir.load_state(&key).unwrap();
    for _ in 0..2 {
        data_dir.save_state(&state).unwrap();
        assert!(list_of("state").is_private().unwrap());
    }
}
