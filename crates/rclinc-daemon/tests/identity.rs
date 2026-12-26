//! Key and state that do not belong together, and starting over with `rclinc reset`. With
//! the real program.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

use rclinc_daemon::DataDir;
use tempfile::TempDir;

/// Without clipboard and network, in case a daemon does start.
const CONFIG: &str = "# mine\n\
                      clipboard.backend = \"none\"\n\
                      notify.enabled = false\n\
                      discovery.dns = false\n\
                      discovery.mdns = false\n\
                      relay.mode = \"disabled\"\n\
                      network.bind = \"127.0.0.1:0\"\n";

/// Something that no state has in the version before.
const OLD_STATE: &str = "tests/fixtures/state/phase-1/state";

fn rclinc(directory: &TempDir, arguments: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(directory.path());
    command.args(arguments.split_whitespace());
    // The service of whoever runs the tests is not our business.
    command
        .env("HOME", directory.path())
        .env_remove("XDG_CONFIG_HOME");
    command.env_remove("RCLINC_LOG").stdin(Stdio::null());
    command.output().unwrap()
}

/// Runs a command that must succeed.
fn succeed(directory: &TempDir, arguments: &str) -> String {
    let output = rclinc(directory, arguments);
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{arguments}: {errors}");
    String::from_utf8(output.stdout).unwrap()
}

/// Runs a command that must fail.
fn fail(directory: &TempDir, arguments: &str) -> String {
    let output = rclinc(directory, arguments);
    assert_eq!(output.status.code(), Some(1), "{arguments}: {output:?}");
    String::from_utf8(output.stderr).unwrap()
}

fn empty() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("config.toml"), CONFIG).unwrap();
    directory
}

/// A device that has founded a group.
fn member() -> TempDir {
    let directory = empty();
    succeed(&directory, "init --name mine");
    directory
}

fn copy(from: &TempDir, to: &TempDir, file: &str) {
    fs::copy(from.path().join(file), to.path().join(file)).unwrap();
}

/// Names and contents of everything in a directory.
fn content(directory: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(directory).unwrap().map(Result::unwrap);
    entries
        .map(|entry| {
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read(entry.path()).unwrap())
        })
        .collect()
}

/// Nothing uses the directory, and nothing changes in it. Afterwards, `reset` helps.
fn assert_refused(directory: &TempDir, reason: &str) {
    let before = content(directory.path());
    for command in ["daemon", "init", "id", "peers", "doctor"] {
        let output = rclinc(directory, command);
        assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
        let text = [output.stdout, output.stderr].concat();
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains(reason), "{command}: {text}");
        if command != "doctor" {
            assert!(text.contains("`rclinc reset`"), "{command}: {text}");
            assert!(text.contains("from the same backup"), "{command}: {text}");
        }
        assert_eq!(content(directory.path()), before, "{command}");
    }
    succeed(directory, "reset --yes");
    let left = content(directory.path());
    assert_eq!(Vec::from_iter(left.keys()), ["config.toml", "lock"]);
    succeed(directory, "init");
}

#[test]
fn invariant_s23_a_state_without_its_key_is_refused() {
    let directory = member();
    fs::remove_file(directory.path().join("identity.key")).unwrap();
    fs::remove_file(directory.path().join("lock")).unwrap();
    assert_refused(
        &directory,
        "identity.key, the key it belongs to, is missing",
    );

    // It makes no difference that this one was never in a group.
    let directory = member();
    let data_dir = DataDir::open(directory.path()).unwrap().unwrap();
    let mut state = data_dir
        .load_state(&data_dir.load_or_create_key().unwrap())
        .unwrap();
    state.records.clear();
    data_dir.save_state(&state).unwrap();
    drop(data_dir);
    fs::remove_file(directory.path().join("identity.key")).unwrap();
    assert_refused(
        &directory,
        "identity.key, the key it belongs to, is missing",
    );
}

#[test]
fn invariant_s23_the_state_of_another_device_is_refused() {
    let (directory, other) = (member(), member());
    copy(&other, &directory, "identity.key");
    fs::remove_file(directory.path().join("lock")).unwrap();
    assert_refused(&directory, "belongs to another device than identity.key");

    // A state in an older format is not converted first.
    let directory = empty();
    copy(&other, &directory, "identity.key");
    let old = Path::new(env!("CARGO_MANIFEST_DIR")).join(OLD_STATE);
    fs::copy(old, directory.path().join("state")).unwrap();
    assert_refused(&directory, "belongs to another device than identity.key");
}

#[test]
fn invariant_s23_a_key_whose_state_is_only_a_backup_is_refused() {
    let directory = member();
    let (state, backup) = ("state", "state.format-2.backup");
    let path = |name: &str| directory.path().join(name);
    fs::rename(path(state), path(backup)).unwrap();
    // With the first line of another format, and without what that format lacks.
    let bytes = fs::read(path(backup)).unwrap();
    let rest = bytes.strip_prefix(b"rclinc-state-3\n").unwrap();
    let rest = rest.strip_suffix(&[0]).unwrap();
    fs::write(path(backup), [b"rclinc-state-2\n", rest].concat()).unwrap();
    fs::remove_file(path("lock")).unwrap();
    assert_refused(&directory, "is missing, but this device had one");
}

/// Right after the first start there is a key and nothing else. A copy from somewhere else
/// does not make a difference.
#[test]
fn a_key_that_was_never_used_is_fine() {
    let (directory, other) = (empty(), member());
    let id = succeed(&directory, "id");
    copy(&other, &directory, "state");
    fs::rename(
        directory.path().join("state"),
        directory.path().join("state.format-3.backup"),
    )
    .unwrap();
    assert_eq!(succeed(&directory, "id"), id);
}

#[test]
fn reset_asks_first_and_says_what_it_would_do() {
    let directory = member();
    let id = succeed(&directory, "id");
    let before = content(directory.path());
    let output = rclinc(&directory, "reset");
    assert_eq!(output.status.code(), Some(1));
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(errors.contains("nothing has been changed; confirm with --yes"));
    let plan = String::from_utf8(output.stdout).unwrap();
    assert!(plan.contains(&format!("{} (mine)\n", id.trim())), "{plan}");
    assert!(plan.contains("deletes identity.key, state. "), "{plan}");
    assert!(plan.contains("has to be paired again"), "{plan}");

    let shown = succeed(&directory, "reset --dry-run");
    let steps = shown.strip_prefix(&plan).unwrap();
    let place = |step: &str| steps.find(step).unwrap();
    assert!(place("ask the daemon to stop") < place("wait until it has ended"));
    assert!(place("wait until it has ended") < place("identity.key"));
    assert!(place("identity.key") < place("state\n"), "{steps}");
    // `--yes` does not make a dry run real.
    assert_eq!(succeed(&directory, "reset --dry-run --yes"), shown);
    assert_eq!(content(directory.path()), before);

    let done = succeed(&directory, "reset --yes");
    assert!(done.contains(&format!("rclinc revoke {}\n", id.trim())));
    assert!(done.contains("Start it with `rclinc daemon`"), "{done}");
    assert!(done.contains("rclinc pair join <code> --name <name>"));
    let left = content(directory.path());
    assert_eq!(left["config.toml"], CONFIG.as_bytes());
    assert_eq!(left.len(), 2, "only the lock besides: {left:?}");
    assert_ne!(succeed(&directory, "id"), id);
}

#[test]
fn without_an_identity_there_is_nothing_to_reset() {
    let directory = empty();
    let missing = tempfile::tempdir().unwrap();
    fs::remove_dir(missing.path()).unwrap();
    for directory in [&directory, &missing] {
        for arguments in ["reset", "reset --yes", "reset --dry-run"] {
            let output = succeed(directory, arguments);
            assert!(output.contains("nothing to reset"), "{output}");
        }
    }
    assert_eq!(content(directory.path()).len(), 1, "not even a lock");
    assert!(!missing.path().exists());
}

/// Files that nobody can read any more are a reason to start over.
#[test]
fn damaged_files_can_be_reset() {
    let directory = empty();
    for file in ["identity.key", "state"] {
        fs::write(directory.path().join(file), "damaged").unwrap();
    }
    assert!(fail(&directory, "id").contains("is damaged"));
    let done = succeed(&directory, "reset --yes");
    assert!(done.contains("The old id is not known here"), "{done}");
    succeed(&directory, "id");
}
