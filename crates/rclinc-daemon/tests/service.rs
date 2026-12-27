//! `rclinc service` and the program that starts the daemon in the background.
//!
//! Only one test really changes how the computer starts, and it is ignored by default.
//! The CI runs it on machines without a user:
//!
//! ```text
//! RCLINC_REAL_SERVICE=1 cargo test -p rclinc-daemon --test service -- --ignored
//! ```
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

use rclinc_daemon::control::{self, Request, Response};
use tempfile::TempDir;

const PATIENCE: Duration = Duration::from_secs(30);

/// A data directory with an unpleasant name, whose daemon uses neither the clipboard
/// nor the network.
fn data_dir(parent: &TempDir) -> PathBuf {
    let path = parent.path().join("own data 資料 ü");
    fs::create_dir(&path).unwrap();
    let config = "clipboard.backend = \"none\"\n\
                  notify.enabled = false\n\
                  discovery.dns = false\n\
                  discovery.mdns = false\n\
                  relay.mode = \"disabled\"\n\
                  network.bind = \"127.0.0.1:0\"\n";
    fs::write(path.join("config.toml"), config).unwrap();
    path
}

fn rclinc(data_dir: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(data_dir);
    command.args(arguments).stdin(Stdio::null());
    command.env_remove("RCLINC_LOG");
    command
}

fn service(data_dir: &Path, arguments: &[&str]) -> Command {
    rclinc(data_dir, &[&["service"], arguments].concat())
}

fn text(output: &Output) -> String {
    let (out, errors) = (&output.stdout, &output.stderr);
    let (out, errors) = (
        String::from_utf8_lossy(out),
        String::from_utf8_lossy(errors),
    );
    format!("{out}{errors}")
}

/// Runs a command that must succeed.
fn succeed(mut command: Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", text(&output));
    text(&output)
}

fn names(directory: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(directory).unwrap().map(Result::unwrap);
    entries.map(|entry| entry.path()).collect()
}

#[test]
fn a_dry_run_shows_everything_and_changes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    for arguments in [
        &["install", "--dry-run", "--replace"][..],
        &["uninstall", "--dry-run"],
        &["status", "--dry-run"],
        &["status", "--json"],
    ] {
        let mut command = service(&data_dir, arguments);
        // So that the settings of whoever runs this do not matter.
        command.env("HOME", home.path());
        command.env_remove("XDG_CONFIG_HOME");
        let output = succeed(command);
        if arguments[0] == "install" {
            assert!(output.contains(data_dir.to_str().unwrap()), "{output}");
            // Tests run from the build directory.
            assert!(output.contains("is in a build directory"), "{output}");
        }
        if arguments[1] == "--json" {
            let expected = "{\"installed\":false,\"running\":false,\"schema\":1}\n";
            assert_eq!(output, expected);
            continue;
        }
        assert!(output.contains("rclinc"), "{output}");
    }
    assert!(names(home.path()).is_empty());
    assert_eq!(names(&data_dir), [data_dir.join("config.toml")]);
}

#[test]
fn a_dry_run_says_that_there_is_a_service_already() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    // Windows has no file for it.
    let file = if cfg!(target_os = "macos") {
        "Library/LaunchAgents/local.rclinc.daemon.plist"
    } else if cfg!(windows) {
        return;
    } else {
        ".config/systemd/user/rclinc.service"
    };
    let file = home.path().join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "made by hand").unwrap();
    let run = |arguments: &[&str]| {
        let mut command = service(&data_dir, arguments);
        command.env("HOME", home.path());
        command.env_remove("XDG_CONFIG_HOME");
        succeed(command)
    };
    // Nobody can tell what that starts.
    let expected = "{\"installed\":true,\"running\":false,\"schema\":1}\n";
    assert_eq!(run(&["status", "--json"]), expected);
    let output = run(&["install", "--dry-run"]);
    assert!(output.contains("exists already"), "{output}");
    assert!(!output.contains("\nwrite "), "{output}");
    let output = run(&["install", "--dry-run", "--replace"]);
    let (remove, write) = (output.find("\nremove "), output.find("\nwrite "));
    assert!(remove.is_some() && remove < write, "{output}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "made by hand");
}

#[test]
fn the_status_tells_which_program_the_service_starts() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    let own = env!("CARGO_BIN_EXE_rclinc");
    // Windows has no file for it.
    let write = |program: &str| {
        let data_dir = data_dir.display();
        let (file, content) = if cfg!(target_os = "macos") {
            let arguments = [program, "--data-dir", &data_dir.to_string()]
                .map(|argument| format!("<string>{argument}</string>"));
            let arguments = arguments.concat();
            let content = format!("<key>ProgramArguments</key><array>{arguments}</array>");
            ("Library/LaunchAgents/local.rclinc.daemon.plist", content)
        } else {
            let content = format!("ExecStart=\"{program}\" --data-dir \"{data_dir}\" daemon");
            (".config/systemd/user/rclinc.service", content)
        };
        let file = home.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();
    };
    if cfg!(windows) {
        return;
    }
    for (program, is_own) in [(own, true), ("/other/rclinc", false)] {
        write(program);
        let run = |arguments: &[&str]| {
            let mut command = service(&data_dir, arguments);
            command.env("HOME", home.path());
            command.env_remove("XDG_CONFIG_HOME");
            succeed(command)
        };
        let status = run(&["status"]);
        assert!(
            status.contains(&format!("program    {program}\n")),
            "{status}"
        );
        let status = run(&["status", "--json"]);
        for part in [
            format!("\"starts\":\"{program}\""),
            format!("\"starts_this_program\":{is_own}"),
            "\"installed\":true,\"running\":false,\"schema\":1,\"starts\"".to_owned(),
        ] {
            assert!(status.contains(&part), "{status}");
        }
    }
}

#[test]
fn a_service_for_another_data_directory_is_left_alone() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    let (file, content) = if cfg!(target_os = "macos") {
        let content = "<string>--data-dir</string><string>/other</string>";
        ("Library/LaunchAgents/local.rclinc.daemon.plist", content)
    } else if cfg!(windows) {
        return;
    } else {
        let content = "ExecStart=\"/bin/rclinc\" --data-dir \"/other\" daemon";
        (".config/systemd/user/rclinc.service", content)
    };
    let file = home.path().join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, content).unwrap();
    let run = |arguments: &[&str]| {
        let mut command = service(&data_dir, arguments);
        command.env("HOME", home.path());
        command.env_remove("XDG_CONFIG_HOME");
        command.output().unwrap()
    };
    for arguments in [
        &["install", "--dry-run", "--replace"][..],
        &["uninstall", "--dry-run"],
    ] {
        let output = run(arguments);
        assert!(!output.status.success());
        assert!(text(&output).contains("another data directory"));
    }
    let status = text(&run(&["status"]));
    assert!(status.contains("for another data directory"), "{status}");
}

#[test]
fn restarting_needs_a_service() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    let mut command = service(&data_dir, &["restart", "--dry-run"]);
    command.env("HOME", home.path());
    command.env_remove("XDG_CONFIG_HOME");
    let output = command.output().unwrap();
    assert!(!output.status.success());
    assert!(
        text(&output).contains("there is no service"),
        "{}",
        text(&output)
    );
}

#[tokio::test]
async fn a_daemon_without_a_service_can_be_stopped_as_well() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let home = tempfile::tempdir().unwrap();
    let mut daemon = rclinc(&data_dir, &["daemon"]);
    let mut daemon = daemon.stderr(Stdio::null()).spawn().unwrap();
    let started = Instant::now();
    while !matches!(control::request(&data_dir, &Request::Id).await, Ok(Some(_))) {
        assert!(started.elapsed() < PATIENCE, "the daemon does not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let run = |arguments: &[&str]| {
        let mut command = service(&data_dir, arguments);
        command.env("HOME", home.path());
        command.env_remove("XDG_CONFIG_HOME");
        succeed(command)
    };
    run(&["stop", "--dry-run"]);
    assert_eq!(daemon.try_wait().unwrap(), None);
    run(&["stop"]);
    assert!(daemon.wait().unwrap().success());
    // There is nothing left to stop.
    assert!(run(&["stop"]).contains("not running"));
}

/// The daemon runs without anybody waiting for it, and ends when it is asked to.
#[tokio::test]
async fn the_background_program_runs_the_daemon_until_it_is_stopped() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rclinc-background"));
    command.arg(&data_dir).kill_on_drop(true);
    let mut program = command.spawn().unwrap();
    let started = Instant::now();
    let ask = async |request| control::request(&data_dir, &request).await;
    while !matches!(ask(Request::Id).await, Ok(Some(Response::Id(_)))) {
        assert!(started.elapsed() < PATIENCE, "the daemon does not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(ask(Request::Stop).await.unwrap(), Some(Response::Done));
    let ended = tokio::time::timeout(PATIENCE, program.wait()).await;
    assert!(ended.unwrap().unwrap().success());
    let log = fs::read_to_string(data_dir.join("daemon.log")).unwrap();
    assert!(log.contains("daemon stopped"), "{log}");
}

/// Installs, replaces and removes a real service, and resets the device in between.
#[test]
#[ignore = "changes what this computer starts at login"]
fn the_service_starts_and_stops_the_daemon() {
    assert!(
        std::env::var_os("RCLINC_REAL_SERVICE").is_some(),
        "this replaces the service of whoever is logged in; see the top of the file"
    );
    let directory = tempfile::tempdir().unwrap();
    let data_dir = data_dir(&directory);
    let status = || succeed(service(&data_dir, &["status"]));
    let before = status();
    assert!(before.contains("service    not installed\n"), "{before}");
    assert!(before.contains("daemon     not running\n"), "{before}");

    // The daemon has to empty a log that somebody else has opened, here one that is longer
    // than the limit, as versions without one leave it.
    let full = "earlier\n".repeat(700_000);
    fs::write(data_dir.join("daemon.log"), &full).unwrap();
    println!("{}", succeed(service(&data_dir, &["install"])));
    let result = std::panic::catch_unwind(|| {
        let running = status();
        println!("{running}");
        assert!(running.contains("service    installed\n"), "{running}");
        assert!(running.contains("daemon     running\n"), "{running}");
        let log = fs::read_to_string(data_dir.join("daemon.log")).unwrap();
        assert!(log.contains("daemon started"), "{log}");
        assert!(!log.contains('\0') && !log.contains("earlier"), "{log}");
        let old = fs::read_to_string(data_dir.join("daemon.log.1")).unwrap();
        assert_eq!(old.len(), 5 * 1024 * 1024);
        assert!(full.ends_with(&old), "not the end of the log");

        let again = service(&data_dir, &["install"]).output().unwrap();
        assert!(!again.status.success());
        assert!(text(&again).contains("exists already"), "{}", text(&again));
        assert_eq!(status(), running, "nothing has changed");
        println!("{}", succeed(service(&data_dir, &["install", "--replace"])));
        assert_eq!(status(), running);

        println!("{}", succeed(service(&data_dir, &["stop"])));
        assert_eq!(
            status(),
            running.replace("daemon     running", "daemon     not running")
        );
        // Restarting also starts one that is not running.
        println!("{}", succeed(service(&data_dir, &["restart", "--dry-run"])));
        println!("{}", succeed(service(&data_dir, &["restart"])));
        assert_eq!(status(), running);
        let log = fs::read_to_string(data_dir.join("daemon.log")).unwrap();
        assert!(log.contains("daemon stopped"), "{log}");
        let state = succeed(service(&data_dir, &["status", "--json"]));
        assert!(
            state.contains("\"installed\":true,\"running\":true"),
            "{state}"
        );

        // A new identity, with the same service.
        let id = || succeed(rclinc(&data_dir, &["id"]));
        let old = id();
        let plan = succeed(rclinc(&data_dir, &["reset", "--dry-run"]));
        println!("{plan}");
        assert_eq!((id(), status()), (old.clone(), running.clone()));
        let done = succeed(rclinc(&data_dir, &["reset", "--yes"]));
        println!("{done}");
        assert!(done.contains("The daemon is running again."), "{done}");
        assert!(done.contains(&format!("rclinc revoke {old}")), "{done}");
        assert_eq!(status(), running);
        assert_ne!(id(), old);
    });
    let removed = succeed(service(&data_dir, &["uninstall"]));
    println!("{removed}");
    result.unwrap();
    assert_eq!(status(), before);
    let nothing = succeed(service(&data_dir, &["uninstall"]));
    assert!(nothing.contains("There is no service"), "{nothing}");
}
