//! State files that released versions of the program have really written, see
//! `scripts/make-state-fixture.sh` and `fixtures/state/README.md`.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use rclinc_core::{Engine, PersistentState, codec::decode_payload};
use rclinc_daemon::DataDir;
use serde_json::Value;
use tempfile::TempDir;

/// Every fixture with its format and what this format lacks at the end.
const FIXTURES: [(&str, u32, &[u8]); 4] = [
    ("phase-1", 1, &[0, 0]),
    ("phase-2", 1, &[0, 0]),
    ("phase-3-early", 2, &[0]),
    ("phase-3", 3, &[]),
];

/// The number of changes the script makes, each of which advances the clock by one.
const CHANGES: u64 = 5;

fn fixture(name: &str) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    tests.join("fixtures").join("state").join(name)
}

/// A data directory as the old version left it.
fn directory(name: &str) -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    fs::copy(fixture(name).join("state"), directory.path().join("state")).unwrap();
    let key = directory.path().join("identity.key");
    fs::copy(fixture(name).join("test-key"), key).unwrap();
    directory
}

/// What the old version stored, read without the code for upgrades.
fn stored(name: &str, format: u32, missing: &[u8]) -> PersistentState {
    let bytes = fs::read(fixture(name).join("state")).unwrap();
    let first_line = format!("rclinc-state-{format}\n");
    let payload = bytes.strip_prefix(first_line.as_bytes()).unwrap();
    decode_payload(&[payload, missing].concat()).unwrap()
}

fn load(directory: &TempDir) -> (PersistentState, Engine) {
    // Programs that another test is just starting hold the locks of this one, too, until
    // they are running.
    let started = Instant::now();
    let data = loop {
        match DataDir::open(directory.path()).unwrap() {
            Ok(data) => break data,
            Err(_) => assert!(started.elapsed() < Duration::from_secs(10)),
        }
        thread::yield_now();
    };
    let key = data.load_or_create_key().unwrap();
    let state = data.load_state(&key).unwrap();
    let engine = Engine::new(key, state.clone()).unwrap();
    (state, engine)
}

#[test]
fn states_of_all_released_versions_are_upgraded_completely() {
    for (name, format, missing) in FIXTURES {
        let before = stored(name, format, missing);
        assert_eq!(before.counter, CHANGES, "{name}");
        assert!(before.cleared_up_to.is_some(), "{name}");
        let directory = directory(name);
        let (after, engine) = load(&directory);
        assert_eq!(after, before, "{name}");
        assert!(
            engine.persistent_state().counter >= before.counter,
            "{name}"
        );
        let revoked = fs::read_to_string(fixture(name).join("revoked")).unwrap();
        let revoked = revoked.trim().parse().unwrap();
        assert!(engine.membership().is_revoked(&revoked), "{name}");
        assert_eq!(engine.membership().members().count(), 2, "{name}");

        // The old file is still there, unless there was nothing to convert.
        let backup = directory
            .path()
            .join(format!("state.format-{format}.backup"));
        let original = fs::read(fixture(name).join("state")).unwrap();
        if format == 3 {
            assert!(!backup.exists());
            assert_eq!(fs::read(directory.path().join("state")).unwrap(), original);
        } else {
            assert_eq!(fs::read(backup).unwrap(), original, "{name}");
        }
        // The second start has nothing left to do.
        assert_eq!(load(&directory).0, before, "{name}");
    }
}

#[test]
fn an_interrupted_upgrade_is_completed_by_the_next_start() {
    for (name, format, missing) in FIXTURES {
        if format == 3 {
            continue;
        }
        let directory = directory(name);
        // The copy exists already, the state is still the old one.
        let backup = directory
            .path()
            .join(format!("state.format-{format}.backup"));
        fs::copy(directory.path().join("state"), &backup).unwrap();
        assert_eq!(load(&directory).0, stored(name, format, missing), "{name}");
        let state = fs::read(directory.path().join("state")).unwrap();
        assert!(state.starts_with(b"rclinc-state-3\n"), "{name}");
        let files = fs::read_dir(directory.path()).unwrap().map(Result::unwrap);
        let backups = files.filter(|file| file.file_name().to_string_lossy().contains("backup"));
        assert_eq!(backups.count(), 1, "{name}");
    }
}

/// The new program lists the same members as the old one did.
#[test]
fn the_program_shows_the_members_of_old_versions() {
    for (name, _, _) in FIXTURES {
        let directory = directory(name);
        let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command.arg("--data-dir").arg(directory.path());
        let output = command.args(["peers", "--json"]).output().unwrap();
        assert!(output.status.success(), "{name}: {output:?}");
        let peers: Value = serde_json::from_slice(&output.stdout).unwrap();
        let peers = peers["peers"].as_array().unwrap().iter();
        let mut shown: Vec<_> = peers
            .map(|peer| {
                let text = |field: &str| peer[field].as_str().unwrap().to_owned();
                (text("id"), text("name"))
            })
            .collect();
        shown.sort();
        // `<id>  <name>  <more>`
        let old = fs::read_to_string(fixture(name).join("peers")).unwrap();
        let mut expected: Vec<_> = old
            .lines()
            .map(|line| {
                let mut columns = line.split("  ").map(str::to_owned);
                (columns.next().unwrap(), columns.next().unwrap())
            })
            .collect();
        expected.sort();
        assert_eq!(shown.len(), 2, "{name}");
        assert_eq!(shown, expected, "{name}");
    }
}
