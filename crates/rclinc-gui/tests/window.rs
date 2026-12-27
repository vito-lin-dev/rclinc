//! The real program with a real window. Needs a screen, a virtual one is enough.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs, io,
    path::Path,
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

/// See `self_test.rs`.
const MARKER: &str = "RCLINC_TEST_MARKER_";

/// Runs the self-test. Everything the system wants to keep for the program goes into `home`.
fn self_test(home: &Path) -> Output {
    let data_dir = home.join("data");
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc-gui"));
    command.arg("--self-test").arg("--data-dir").arg(data_dir);
    for variable in [
        "HOME",
        "CFFIXED_USER_HOME",
        "LOCALAPPDATA",
        "APPDATA",
        "TMPDIR",
    ] {
        command.env(variable, home);
    }
    for variable in [
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
    ] {
        command.env(variable, home.join(variable));
    }
    command.output().unwrap()
}

/// Looks for `needles` in all files below `directory`. Returns how many files there are.
fn search(directory: &Path, needles: &[&[u8]]) -> io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            count += search(&path, needles)?;
        } else if kind.is_file() {
            let content = fs::read(&path)?;
            for needle in needles {
                let found = content
                    .windows(needle.len())
                    .any(|window| window == *needle);
                assert!(!found, "found in {}", path.display());
            }
            count += 1;
        }
    }
    Ok(count)
}

/// Like `search`, once nobody changes the files any more. On Windows, the processes of the
/// web view end a little later than the program. Until then, they lock and rename some.
fn search_patiently(directory: &Path, needles: &[&[u8]]) -> usize {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match search(directory, needles) {
            Ok(count) => return count,
            Err(error) if Instant::now() > end => panic!("{error}"),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

#[test]
#[ignore = "needs a screen"]
fn invariant_s20_s21_the_window_shows_text_as_it_is_and_keeps_none() {
    // Short, because the path of a socket has a limit.
    let home = tempfile::tempdir().unwrap();
    let output = self_test(home.path());
    let said = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    println!("{said}{errors}");
    assert!(output.status.success(), "{:?}", output.status);
    assert!(said.contains("screens are fine"));

    assert!(!said.contains(MARKER) && !errors.contains(MARKER));
    let wide: Vec<u8> = MARKER.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let count = search_patiently(home.path(), &[MARKER.as_bytes(), &wide]);
    println!("looked into {count} files");
    assert!(count > 0);
}

#[test]
fn a_self_test_never_uses_the_default_data_directory() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc-gui"));
    let output = command.arg("--self-test").output().unwrap();
    assert!(!output.status.success());
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(errors.contains("--data-dir"), "{errors}");
}
