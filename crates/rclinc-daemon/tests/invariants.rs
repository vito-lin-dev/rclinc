//! Safety invariants that concern the whole daemon.
//!
//! This test binary installs the log of the program with the most detailed
//! setting a user can choose, so it also sees what the network library writes.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{
    fs,
    hash::{Hash, Hasher},
    io::{self, Write},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

use rclinc_core::{Command, ContentHash, ImageData, MAX_TEXT_BYTES, Selection, Sensitivity};
use rclinc_daemon::{
    control::{Request, Response},
    logging::LogSettings,
};
use support::{Device, MARKER, PATIENCE, eventually, two_devices};
use tokio::time::timeout;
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

/// A picture that repeats the marker, in a file that also contains it as it is.
fn marked_image() -> ImageData {
    let marker = MARKER.as_bytes();
    let png = rclinc_image::encode(400, 300, false, |y, row| {
        for (x, byte) in row.iter_mut().enumerate() {
            // Different enough that the file does not get tiny.
            *byte = marker[x % marker.len()] ^ (x as u8).wrapping_mul(y as u8) >> 5;
        }
        Ok(())
    });
    let png = png.unwrap();
    // A comment right after the header, which is always 33 bytes long.
    let mut comment = b"tEXt".to_vec();
    comment.extend(b"Comment\0");
    comment.extend(marker);
    let checksum = !comment.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 * (crc & 1))
        })
    });
    let length = u32::try_from(comment.len() - 4).unwrap();
    let (header, rest) = png.as_bytes().split_at(33);
    let parts = [
        header,
        &length.to_be_bytes(),
        &comment,
        &checksum.to_be_bytes(),
        rest,
    ];
    ImageData::new(parts.concat())
}

/// Pieces of a file that would be found if the file was somewhere, in several notations.
fn traces(name: &str, png: &ImageData) -> Vec<(String, Vec<u8>)> {
    let middle = png.len() / 2;
    let mut traces = vec![(
        format!("the header of {name}"),
        png.as_bytes()[16..29].to_vec(),
    )];
    for piece in [
        &png.as_bytes()[middle..][..12],
        &png.as_bytes()[png.len() - 40..][..12],
    ] {
        let hex: String = piece.iter().map(|byte| format!("{byte:02x}")).collect();
        let list = format!("{piece:?}");
        traces.push((format!("bytes of {name}"), piece.to_vec()));
        traces.push((format!("hex of {name}"), hex.into_bytes()));
        traces.push((
            format!("a list of {name}"),
            list.trim_matches(['[', ']']).into(),
        ));
    }
    traces
}

/// The two numbers that make up the fingerprint of an image, in several notations. Its type gives
/// them to nobody but a hasher.
fn traces_of_fingerprint(png: &ImageData) -> Vec<(String, Vec<u8>)> {
    #[derive(Default)]
    struct Collector(Vec<u8>);
    impl Hasher for Collector {
        fn write(&mut self, bytes: &[u8]) {
            self.0.extend(bytes);
        }
        fn finish(&self) -> u64 {
            0
        }
    }
    let mut collector = Collector::default();
    let checked = rclinc_image::check(png.as_bytes()).unwrap();
    checked.fingerprint.hash(&mut collector);
    // Before them, there may be the length of the array.
    let numbers = &collector.0[collector.0.len() - 16..];
    let mut traces = Vec::new();
    for number in numbers.as_chunks::<8>().0 {
        let number = u64::from_ne_bytes(*number);
        assert_ne!(number, 0);
        for trace in [
            number.to_be_bytes().to_vec(),
            number.to_le_bytes().to_vec(),
            number.to_string().into_bytes(),
            format!("{number:x}").into_bytes(),
        ] {
            traces.push(("the fingerprint".to_owned(), trace));
        }
    }
    traces
}

/// Sends an image along every path it can take.
#[tokio::test]
async fn invariant_s26_nothing_of_an_image_is_on_disk_or_in_logs() {
    let logs = capture_logs();
    let (mut a, mut b) = two_devices().await;
    for device in [&mut a, &mut b] {
        device.stop().await;
        device.images = true;
        device.start().await;
    }
    b.wait_for_status(|status| status.online == 1).await;
    let png = marked_image();
    assert!(png.len() > 1_000);
    let hash = ContentHash::of_bytes(png.as_bytes());
    let arrives = async |device: &Device| {
        let arrival = device.clipboard.wait_for_image(hash);
        timeout(PATIENCE, arrival).await.unwrap();
    };
    a.clipboard
        .copy_image(png.clone(), Sensitivity::NotSensitive);
    arrives(&b).await;
    let small = match b.request(Request::Thumbnail(Selection::Number(1))).await {
        Response::Thumbnail(Some(small)) => small.0,
        other => panic!("{other:?}"),
    };
    // Something else, then the image again from the history of the other device.
    a.clipboard.copy("a text", Sensitivity::NotSensitive);
    b.wait_for_text("a text").await;
    a.wait_for_status(|status| status.history == 2).await;
    b.request(Request::Command(Command::Copy(Selection::Number(2))))
        .await;
    let is_first = async || a.history().await[0].image.is_some();
    eventually(is_first).await;
    arrives(&a).await;
    // One that is broken, one that is too large and one that nobody may see.
    let broken = ImageData::new(png.as_bytes()[..png.len() - 20].to_vec());
    a.clipboard.copy_image(broken, Sensitivity::NotSensitive);
    a.clipboard.copy_image(png.clone(), Sensitivity::Sensitive);

    let mut stored = [files_in_use(a.path()), files_in_use(b.path())].concat();
    b.stop().await;
    stored.extend(files(b.path()));
    b.start().await;
    b.wait_for_status(|status| status.history == 2).await;
    a.command(Command::ClearHistory).await;
    b.wait_for_status(|status| status.history == 0).await;
    tokio::join!(a.stop(), b.stop());
    stored.extend([files(a.path()), files(b.path())].concat());

    let mut traces = [traces("the image", &png), traces("the thumbnail", &small)].concat();
    traces.push(("the marker".to_owned(), MARKER.into()));
    traces.extend(traces_of_fingerprint(&png));
    let logs = logs.0.lock().unwrap();
    assert!(contains(&logs, b"writing an image to the clipboard"));
    for (what, trace) in &traces {
        assert!(!contains(&logs, trace), "found {what} in the logs");
        for (name, content) in &stored {
            assert!(!contains(content, trace), "found {what} in {name}");
        }
    }
    // The same traces are found where the image is.
    assert!(contains(png.as_bytes(), &traces[1].1) && contains(png.as_bytes(), MARKER.as_bytes()));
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
