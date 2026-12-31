//! The real program with a real window. Needs a screen, a virtual one is enough.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    io::{self, BufRead, BufReader, Lines},
    path::Path,
    process::{Child, ChildStdout, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

/// See `self_test.rs`.
const MARKER: &str = "RCLINC_TEST_MARKER_";

/// The program with a self-test. Everything the system wants to keep for it goes into `home`.
fn program(home: &Path) -> Command {
    let data_dir = home.join("data");
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc-gui"));
    command.arg("--data-dir").arg(data_dir);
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
    command
}

fn self_test(home: &Path) -> Output {
    program(home).arg("--self-test").output().unwrap()
}

/// A program that goes on running, and what it says. Ends with the test.
struct Running(Child, Lines<BufReader<ChildStdout>>);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    /// Starts one that says it is `version`, and waits until it is the one for `home`.
    fn start(home: &Path, version: &str) -> Self {
        let mut command = program(home);
        command.args(["--self-test", "--pretend", version]);
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut running = Self(child, lines);
        assert_eq!(running.says(), "self-test: waiting");
        running
    }

    /// The next line. If the program ends without one, this fails.
    fn says(&mut self) -> String {
        self.1.next().unwrap().unwrap()
    }

    fn has_ended_well(&mut self) {
        assert!(self.0.wait().unwrap().success());
    }

    fn is_running(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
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

/// Bytes in the middle of the picture on one of the screens.
fn trace_of_picture() -> Vec<u8> {
    let picture = rclinc_ui_model::samples::picture();
    let middle = picture.len() / 2;
    picture.as_bytes()[middle..middle + 16].to_vec()
}

/// Also S26: nothing of a picture is kept either.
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
    let count = search_patiently(
        home.path(),
        &[MARKER.as_bytes(), &wide, &trace_of_picture()],
    );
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

#[test]
#[ignore = "needs a screen"]
fn a_second_one_of_the_same_version_only_opens_the_window() {
    let home = tempfile::tempdir().unwrap();
    let mut first = Running::start(home.path(), "0.1.1 (aaaaaaa)");
    let mut second = program(home.path());
    second.args(["--self-test", "--pretend", "0.1.1 (aaaaaaa)"]);
    let second = second.output().unwrap();
    assert!(second.status.success());
    assert_eq!(String::from_utf8_lossy(&second.stdout), "");
    assert_eq!(first.says(), "self-test: asked to Open");
    assert!(first.is_running());
}

/// Also if the first one is from before 0.1.1, which tells no version.
#[test]
#[ignore = "needs a screen"]
fn another_version_ends_the_first_one_and_goes_on() {
    for older in ["0.1.1 (aaaaaaa)", "none"] {
        let home = tempfile::tempdir().unwrap();
        let mut first = Running::start(home.path(), older);
        let mut second = Running::start(home.path(), "0.1.1 (bbbbbbb)");
        if older == "none" {
            assert_eq!(first.says(), "self-test: asked to Open");
        }
        assert_eq!(first.says(), "self-test: asked to Quit");
        first.has_ended_well();
        assert!(second.is_running());

        // An installer still ends it.
        let quit = program(home.path()).arg("--quit").status().unwrap();
        assert!(quit.success());
        second.has_ended_well();
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_first_one_that_does_not_answer_is_explained_and_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let mut first = Running::start(home.path(), "deaf");
    let start = Instant::now();
    let second = self_test(home.path());
    let said = String::from_utf8_lossy(&second.stdout);
    let errors = String::from_utf8_lossy(&second.stderr);
    println!("{said}{errors}");
    assert!(second.status.success());
    // The explanation, in both languages.
    assert_eq!(said, "self-test: 2 screens are fine\n");
    assert!(errors.contains("does not answer"), "{errors}");
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(first.is_running());
}
