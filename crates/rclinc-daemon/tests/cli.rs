//! The real program, talking to daemons that run inside the test. See
//! `program.rs` for daemons started through the program.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{ffi::OsString, process::Stdio};

use rclinc_client::Connection;
use rclinc_clipboard::platform::ControlListener;
use rclinc_core::{
    ClipText, Command as EngineCommand, DeviceId, Direction, MAX_TEXT_BYTES, PairingCode,
    Sensitivity,
};
use rclinc_daemon::control::{GroupReport, PairingReport, Request, Response};
use rclinc_net::MemoryLookup;
use serde_json::Value;
use support::{Device, MARKER, PATIENCE, two_devices};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    time::timeout,
};

/// Commands whose output people pass on to others.
const REPORTS: [&str; 9] = [
    "doctor",
    "doctor --json",
    "doctor --redact",
    "reset --dry-run",
    "service status",
    "service status --dry-run",
    "service install --dry-run --replace",
    "service uninstall --dry-run",
    "status",
];

fn rclinc(device: &Device, arguments: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command
        .arg("--data-dir")
        .arg(device.path())
        .args(arguments.split_whitespace())
        .env_remove("RCLINC_LOG")
        .env_remove("RCLINC_LOG_DEPENDENCIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// Runs the program to its end. Returns success, output and error output.
async fn run(device: &Device, arguments: &str) -> (bool, String, String) {
    let output = timeout(PATIENCE, rclinc(device, arguments).output());
    let output = output.await.unwrap().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// Runs a command with `--json` and parses what it prints.
async fn json(device: &Device, arguments: &str) -> Value {
    let (ok, output, errors) = run(device, &format!("{arguments} --json")).await;
    assert!(ok, "{errors}");
    let value: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["schema"], 1);
    value
}

/// Like [`run`], with `input` as standard input.
async fn run_with_input(device: &Device, arguments: &str, input: &[u8]) -> (bool, String) {
    let mut command = rclinc(device, arguments);
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let work = async {
        stdin.write_all(input).await.unwrap();
        drop(stdin);
        child.wait_with_output().await.unwrap()
    };
    let output = timeout(PATIENCE, work).await.unwrap();
    let errors = String::from_utf8(output.stderr).unwrap();
    (output.status.success(), errors)
}

/// Starts `pair start` and reads the code it shows.
async fn show_code(device: &Device) -> (Child, String) {
    let mut child = rclinc(device, "pair start").spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.as_mut().unwrap()).lines();
    let find = async {
        loop {
            let line = lines.next_line().await.unwrap().unwrap();
            if let Some((_, code)) = line.split_once("pair join ") {
                return code.to_owned();
            }
        }
    };
    let code = timeout(PATIENCE, find).await.unwrap();
    (child, code)
}

async fn founder_and_stranger() -> (Device, Device) {
    let lookup = MemoryLookup::new();
    let (a, b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    a.command(EngineCommand::Init { name: None }).await;
    (a, b)
}

#[tokio::test]
async fn two_terminals_can_pair() {
    let (mut a, mut b) = founder_and_stranger().await;
    let (a_id, b_id) = (a.id().await, b.id().await);
    let (sponsor, code) = show_code(&a).await;
    let (ok, output, errors) = run(&b, &format!("pair join {code} --peer {a_id}")).await;
    assert!(ok, "{errors}");
    assert!(output.contains(&a_id.to_string()), "{output}");
    let output = timeout(PATIENCE, sponsor.wait_with_output());
    let output = output.await.unwrap().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(&b_id.to_string()), "{text}");

    b.wait_for_status(|status| status.online == 1).await;
    let peers = json(&b, "peers").await;
    let peers = peers["peers"].as_array().unwrap().iter();
    let own: Vec<_> = peers.map(|peer| peer["this_device"].as_bool()).collect();
    assert!(own.len() == 2 && own.contains(&Some(true)) && own.contains(&Some(false)));
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn a_failed_pairing_ends_both_programs_with_an_error() {
    let (mut a, mut b) = founder_and_stranger().await;
    let (mut sponsor, code) = show_code(&a).await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let arguments = format!("pair join {wrong} --peer {}", a.id().await);
    let (ok, _, errors) = run(&b, &arguments).await;
    assert!(!ok && errors.contains("the code was wrong"), "{errors}");
    let status = timeout(PATIENCE, sponsor.wait()).await.unwrap().unwrap();
    assert!(!status.success());
    let mut errors = String::new();
    let stream = sponsor.stderr.as_mut().unwrap();
    stream.read_to_string(&mut errors).await.unwrap();
    assert!(errors.contains("the code is void"), "{errors}");
    tokio::join!(a.stop(), b.stop());
}

/// The names of both members as `rclinc peers` shows them to everybody.
async fn names(device: &Device) -> Vec<String> {
    let peers = json(device, "peers").await;
    let peers = peers["peers"].as_array().unwrap().iter();
    let mut names: Vec<_> = peers
        .map(|peer| peer["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

/// The name travels as an argument, over the network and into a notification.
#[tokio::test]
async fn invariant_s19_a_name_chosen_when_joining_stays_a_name() {
    const NAME: &str = "\"; $(id) \\ <b>'書房'";
    let lookup = MemoryLookup::new();
    let (mut a, mut b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    let own = Some(support::name("a"));
    a.command(EngineCommand::Init { name: own }).await;
    let (sponsor, code) = show_code(&a).await;
    let peer = a.id().await.to_string();
    let join = |name: String| {
        let mut command = rclinc(&b, "pair join");
        command.args([&code, "--peer", &peer, "--name", &name]);
        async move { timeout(PATIENCE, command.output()).await.unwrap().unwrap() }
    };

    // The code survives this, because nothing is sent.
    for (bad, reason) in [
        ("red \u{1b}[31m".to_owned(), "control characters"),
        ("a\nb".to_owned(), "control characters"),
        ("x".repeat(65), "64 bytes"),
    ] {
        let output = join(bad).await;
        let errors = String::from_utf8(output.stderr).unwrap();
        assert!(
            !output.status.success() && errors.contains(reason),
            "{errors}"
        );
    }

    let output = join(NAME.to_owned()).await;
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{output:?}",
        output = output.stderr
    );
    assert!(!text.contains("--name"), "{text}");
    let sponsor = timeout(PATIENCE, sponsor.wait_with_output());
    let shown = String::from_utf8(sponsor.await.unwrap().unwrap().stdout).unwrap();
    let id = b.id().await;
    assert!(
        shown.ends_with(&format!("added {NAME} ({id})\n")),
        "{shown}"
    );

    b.wait_for_status(|status| status.online == 1).await;
    for device in [&a, &b] {
        assert_eq!(names(device).await, [NAME, "a"]);
    }
    let notices = a.notifier.notices();
    let notice = &notices[0];
    assert_eq!(notice.title, "New device in your group");
    assert!(notice.body.contains(NAME), "{notices:?}");
    // It also stays after a restart.
    b.stop().await;
    b.start().await;
    assert_eq!(b.status().await.name.as_str(), NAME);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn joining_without_a_name_tells_the_one_the_others_see() {
    let (mut a, mut b) = founder_and_stranger().await;
    let (sponsor, code) = show_code(&a).await;
    let arguments = format!("pair join {code} --peer {}", a.id().await);
    let (ok, output, errors) = run(&b, &arguments).await;
    assert!(ok, "{errors}");
    let name = format!("device-{}", b.id().await.short());
    let hint = format!("see this device as \"{name}\". Next time, `--name` chooses");
    assert!(output.contains(&hint), "{output}");
    assert!(names(&a).await.contains(&name));
    timeout(PATIENCE, sponsor.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    tokio::join!(a.stop(), b.stop());
}

/// Windows has no signal that a test could send to a single program.
#[cfg(unix)]
#[tokio::test]
async fn interrupting_pair_start_voids_the_code() {
    let (mut a, mut b) = founder_and_stranger().await;
    let (mut sponsor, _) = show_code(&a).await;
    assert_eq!(a.pairing().await, PairingReport::Waiting);
    let id = sponsor.id().unwrap().to_string();
    let kill = Command::new("kill").args(["-INT", &id]).status();
    assert!(kill.await.unwrap().success());
    let status = timeout(PATIENCE, sponsor.wait()).await.unwrap().unwrap();
    assert_eq!(status.code(), Some(1));
    assert_eq!(a.pairing().await, PairingReport::Expired);
    tokio::join!(a.stop(), b.stop());
}

/// Takes the place of a daemon at the control channel.
async fn answer_as_daemon(listener: ControlListener, answer: impl Fn(Request) -> Response) {
    loop {
        let stream = listener.accept().await.unwrap();
        let mut connection = Connection::accept(stream).await.unwrap();
        let response = answer(connection.receive(1024).await.unwrap());
        connection.send(&response, 1024).await.unwrap();
        // Until the other side has read everything. On Windows, the rest would be lost.
        let _ = connection.into_stream().read_u8().await;
    }
}

/// When the daemon says so is tested with a time of its own, next to its code.
#[tokio::test]
async fn an_expired_code_ends_pair_start_with_an_error() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    device.stop().await;
    let id = DeviceId::from_bytes([7; 32]);
    let listener = ControlListener::bind(device.path()).await.unwrap();
    let daemon = answer_as_daemon(listener, move |request| match request {
        Request::Id => Response::Id(id),
        Request::PairStart => Response::PairingCode(PairingCode::try_from(42).unwrap()),
        Request::PairStatus => Response::Pairing(PairingReport::Expired),
        other => panic!("{other:?}"),
    });
    let output = tokio::select! {
        () = daemon => unreachable!(),
        output = timeout(PATIENCE, rclinc(&device, "pair start").output()) => output,
    };
    let output = output.unwrap().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let errors = String::from_utf8(output.stderr).unwrap();
    let expected = "Error: the code has expired; run `rclinc pair start` again to get a new one";
    assert_eq!(errors.trim_end(), expected);
    // Both commands in full, and nothing that is only for terminals.
    let text = String::from_utf8(output.stdout).unwrap();
    let expected = format!(
        "Run this on the new device within 5 minutes:\n\n    rclinc pair join 000042\n\n\
         If it is on another network, run this instead:\n\n    \
         rclinc pair join 000042 --peer {id}\n\n"
    );
    assert_eq!(text, expected);
}

#[tokio::test]
async fn texts_are_printed_only_on_request() {
    let (mut a, mut b) = two_devices().await;
    let text = format!("{MARKER}cli");
    let (ok, output, errors) = run(&a, &format!("push {text}")).await;
    assert!(ok, "{errors}");
    assert_eq!((output, errors), (String::new(), String::new()));
    b.wait_for_text(&text).await;

    for arguments in ["history", "history --json"] {
        let (_, listing, _) = run(&b, arguments).await;
        assert!(listing.contains(&text.len().to_string()), "{listing}");
        assert!(!listing.contains(MARKER), "{listing}");
        let (_, shown, _) = run(&b, &format!("{arguments} --show")).await;
        assert!(shown.contains(&text), "{shown}");
    }
    let entry = &json(&b, "history").await["entries"][0];
    assert_eq!(entry["length"], text.len());
    assert_eq!(entry.get("text"), None);
    let copied = run(
        &b,
        &format!("copy --hash {}", entry["hash"].as_str().unwrap()),
    )
    .await;
    assert!(copied.0 && !copied.1.contains(&text), "{copied:?}");

    let (ok, _, _) = run(&a, "clear").await;
    assert!(ok);
    support::eventually(async || b.history().await.is_empty()).await;
    let status = json(&b, "status").await;
    assert_eq!(status["clipboard"]["backend"], "mock");
    assert_eq!(
        (&status["members"], &status["online"]),
        (&2.into(), &1.into())
    );
    let events = json(&b, "events").await;
    // A refused attempt to connect can come before it.
    let mut events = events["events"].as_array().unwrap().iter();
    let is_joined = |event: &&Value| event["text"].as_str().unwrap().contains("joined");
    let joined = events.find(is_joined).unwrap();
    assert_eq!(joined["severity"], "info");
    assert!(joined["time_ms"].as_u64().unwrap() > 1_600_000_000_000);
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn the_menu_needs_a_terminal() {
    let (mut a, mut b) = two_devices().await;
    let (ok, output, errors) = run(&a, "pick").await;
    assert!(!ok && output.is_empty(), "{output}");
    assert!(errors.contains("rclinc history --json"), "{errors}");
    tokio::join!(a.stop(), b.stop());
}

/// Scripts must be able to rely on getting the text itself.
#[tokio::test]
async fn control_characters_are_only_replaced_for_terminals() {
    let (mut a, mut b) = two_devices().await;
    let text = "\u{1b}[31mred\r\n";
    a.command(EngineCommand::Push(ClipText::new(text.to_owned())))
        .await;
    let (_, output, _) = run(&a, "history --show").await;
    assert!(output.contains(text), "{output:?}");
    tokio::join!(a.stop(), b.stop());
}

/// Texts travel while everything happens that the user is told about.
#[tokio::test]
async fn invariant_s18_notices_and_reports_contain_no_clipboard_text() {
    let (mut a, mut b) = two_devices().await;
    let text = |label: &str| format!("{MARKER}{label}");
    a.clipboard.copy(&text("one"), Sensitivity::NotSensitive);
    b.wait_for_text(&text("one")).await;
    a.clipboard.copy(&text("secret"), Sensitivity::Sensitive);
    b.clipboard.copy(&text("two"), Sensitivity::NotSensitive);
    a.wait_for_text(&text("two")).await;

    let mut stranger = Device::new(&MemoryLookup::new()).await;
    let id = stranger.id().await;
    let name = support::name("\"; $(id) \\ 'x'");
    let device = id.into();
    a.command(EngineCommand::AddMember { device, name }).await;
    b.wait_for_status(|status| status.members == 3).await;
    b.command(EngineCommand::Revoke {
        device: id,
        cascade: false,
    })
    .await;
    a.wait_for_status(|status| status.members == 2).await;
    b.command(EngineCommand::Revoke {
        device: a.id().await,
        cascade: false,
    })
    .await;
    a.wait_for_status(|status| status.group == GroupReport::Revoked)
        .await;

    let mut output = String::new();
    // The last one ends its daemon.
    let reports = REPORTS.map(|command| (&a, command));
    for (device, command) in reports.into_iter().chain([(&b, "reset --yes")]) {
        let mut command = rclinc(device, command);
        // The settings of whoever runs this are not our business.
        command
            .env("HOME", device.path())
            .env_remove("XDG_CONFIG_HOME");
        let result = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
        for stream in [result.stdout, result.stderr] {
            output.push_str(&String::from_utf8(stream).unwrap());
        }
    }
    let titles = |device: &Device| {
        let notices = device.notifier.notices();
        notices
            .iter()
            .map(|notice| notice.title)
            .collect::<Vec<_>>()
    };
    let (added, removed) = ("New device in your group", "Device removed from your group");
    assert_eq!(
        titles(&a)[1..],
        [added, removed, "This device has been removed"]
    );
    assert_eq!(titles(&b), [added, removed, removed]);
    for notice in [a.notifier.notices(), b.notifier.notices()].concat() {
        output.push_str(&format!("{notice:?}\n"));
    }
    assert!(output.contains("daemon     running"), "{output}");
    assert!(output.contains("has no identity any more"), "{output}");
    assert!(output.contains("$(id)"), "the name is there: {output}");
    assert!(!output.contains(MARKER), "{output}");
    tokio::join!(a.stop(), b.stop(), stranger.stop());
}

/// Names the data directory for [`the_program_of_this_build`].
const PROGRAM_DATA: &str = "RCLINC_TEST_PROGRAM_DATA";

/// The arguments for it.
const PROGRAM_ARGUMENTS: &str = "RCLINC_TEST_PROGRAM_ARGUMENTS";

/// Between what the test framework says and what the program says.
const PROGRAM_STARTS: &str = "== the program starts ==\n";

/// Not a test, but the program itself, for [`doctor`]. Without the variables it does nothing.
#[test]
fn the_program_of_this_build() {
    let Some(data_dir) = std::env::var_os(PROGRAM_DATA) else {
        return;
    };
    let words = std::env::var(PROGRAM_ARGUMENTS).unwrap();
    let words = words.split_whitespace().map(OsString::from);
    let arguments = ["rclinc".into(), "--data-dir".into(), data_dir];
    print!("{PROGRAM_STARTS}");
    let result = rclinc_daemon::cli::run_as(arguments.into_iter().chain(words));
    std::process::exit(i32::from(result.is_err()));
}

/// Runs `doctor` without looking at the settings of whoever runs the tests. It compares
/// versions, and somebody may make a commit and build the program again while the tests run.
/// So this uses the program that is part of the test, like the daemon.
async fn doctor(device: &Device, arguments: &str) -> (bool, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["the_program_of_this_build", "--exact", "--nocapture"]);
    command
        .env(PROGRAM_DATA, device.path())
        .env(PROGRAM_ARGUMENTS, format!("doctor {arguments}"))
        .env_remove("RCLINC_LOG")
        .env_remove("RCLINC_LOG_DEPENDENCIES")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
        .env("HOME", device.path())
        .env_remove("XDG_CONFIG_HOME");
    let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let (_, report) = text.split_once(PROGRAM_STARTS).unwrap();
    (output.status.success(), report.to_owned())
}

#[tokio::test]
async fn the_doctor_looks_at_a_real_daemon() {
    let (mut a, mut b) = two_devices().await;
    // They are sorted by id, which is random.
    let peers = a.peers().await;
    let peer = peers.iter().find(|peer| peer.online.is_some()).unwrap();
    let (name, id) = (peer.name.to_string(), peer.id.short());
    // The settings the test has started it with.
    let settings = "discovery.mdns = false\ndiscovery.dns = false\nrelay.mode = \"disabled\"\n";
    std::fs::write(a.path().join("config.toml"), settings).unwrap();
    let (healthy, report) = doctor(&a, "").await;
    assert!(healthy, "{report}");
    for line in [
        &format!(
            "ok    version    {}, the same as the daemon\n",
            rclinc_client::VERSION
        ),
        "ok    key        only you",
        "ok    control    only you",
        "ok    settings ",
        "ok    clipboard ",
        "ok    sync ",
        "ok    dns        the public DNS service is not used\n",
        "ok    firewall   ",
        "ok    clock ",
    ] {
        assert!(report.contains(line), "{line}: {report}");
    }
    let member = format!("ok    members    {name} ({id}) is connected directly, 127.0.0.1:");
    assert!(report.contains(&member), "{report}");
    assert!(report.contains("listening on 127.0.0.1:"), "{report}");

    let (healthy, redacted) = doctor(&a, "--redact").await;
    assert!(healthy);
    for secret in ["127.0.0.1", &id, &format!(" {name} ")] {
        assert!(report.contains(secret), "{secret}: {report}");
        assert!(!redacted.contains(secret), "{secret}: {redacted}");
    }
    let member = "ok    members    <name-1> (<device-1>) is connected directly, <address-1>:";
    assert!(redacted.contains(member), "{redacted}");

    a.stop().await;
    let before = std::fs::read(a.path().join("state")).unwrap();
    let (healthy, report) = doctor(&a, "--json").await;
    assert!(!healthy);
    let report: Value = serde_json::from_str(&report).unwrap();
    let checks = report["checks"].as_array().unwrap().iter();
    let checks: Vec<_> = checks
        .map(|check| {
            (
                check["check"].as_str().unwrap(),
                check["level"].as_str().unwrap(),
            )
        })
        .collect();
    let expected = [
        ("version", "ok"),
        ("daemon", "fail"),
        ("key", "ok"),
        ("settings", "ok"),
    ];
    assert_eq!(checks, expected);
    assert_eq!(std::fs::read(a.path().join("state")).unwrap(), before);
    b.stop().await;
}

/// It must not leave anything behind in a place that is not in use.
#[tokio::test]
async fn the_doctor_creates_nothing() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    device.stop().await;
    let nowhere = device.path().join("missing");
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(&nowhere).arg("doctor");
    command
        .env("HOME", device.path())
        .env_remove("XDG_CONFIG_HOME");
    let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success());
    assert!(
        report.contains("NOT RUNNING") && report.contains("no key yet"),
        "{report}"
    );
    assert!(!nowhere.exists());
}

#[tokio::test]
async fn push_reads_standard_input() {
    let (mut a, mut b) = two_devices().await;
    let text = format!("{MARKER}stdin\n\n");
    let (ok, errors) = run_with_input(&a, "push", text.as_bytes()).await;
    assert!(ok, "{errors}");
    b.wait_for_text(&text).await;

    let too_large = vec![b'x'; MAX_TEXT_BYTES + 1];
    let (ok, errors) = run_with_input(&a, "push", &too_large).await;
    assert!(!ok && errors.contains("larger than"), "{errors}");
    let (ok, errors) = run_with_input(&a, "push", &too_large[1..]).await;
    assert!(ok, "{errors}");
    b.wait_for_status(|status| status.history == 2).await;
    tokio::join!(a.stop(), b.stop());
}

#[tokio::test]
async fn the_help_of_push_warns_about_arguments() {
    let device = Device::new(&MemoryLookup::new()).await;
    let (ok, help, _) = run(&device, "push --help").await;
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(ok && help.contains("stays in your shell history"), "{help}");
    assert!(help.contains("list of processes"), "{help}");
}

#[tokio::test]
async fn without_a_daemon_only_the_files_are_used() {
    let lookup = MemoryLookup::new();
    let mut device = Device::new(&lookup).await;
    let id = device.id().await;
    device.stop().await;
    assert_eq!(run(&device, "id").await.1.trim(), id.to_string());
    assert!(run(&device, "init --name box").await.0);
    let (ok, _, errors) = run(&device, "init").await;
    assert!(!ok && errors.contains("already belongs"), "{errors}");
    let status = json(&device, "status").await;
    assert_eq!(
        (&status["daemon_running"], &status["group"]),
        (&false.into(), &"member".into())
    );
    for command in [
        "push text",
        "copy 1",
        "pair start",
        "pair join 123456",
        "events --json",
        "history --json",
    ] {
        let (ok, output, errors) = run(&device, command).await;
        assert_eq!(output, "");
        assert!(!ok && errors.contains("not running"), "{command}: {errors}");
    }
}

#[tokio::test]
async fn a_mistake_in_the_log_settings_keeps_the_daemon_from_starting() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(directory.path());
    command.arg("daemon").kill_on_drop(true);
    command.env("RCLINC_LOG_DEPENDENCIES", "trace");
    let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
    assert!(!output.status.success());
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(errors.contains("the only possible value is"), "{errors}");
}

#[tokio::test]
async fn a_daemon_with_unusable_relays_does_not_start() {
    let mut device = Device::new(&MemoryLookup::new()).await;
    device.stop().await;
    for (urls, reason) in [
        ("", "relay.urls is empty"),
        ("\"http://a.example\"", "https://"),
    ] {
        // No clipboard and no notifications, in case the daemon starts after all.
        let config = format!(
            "clipboard.backend = \"none\"\nnotify.enabled = false\nrelay.mode = \"custom\"\nrelay.urls = [{urls}]\n"
        );
        std::fs::write(device.path().join("config.toml"), config).unwrap();
        let (ok, _, errors) = run(&device, "daemon").await;
        assert!(!ok && errors.contains(reason), "{errors}");
    }
}

/// Describes images without ever printing them, and waits for those on another device.
#[tokio::test]
async fn an_image_is_there_when_copy_has_ended() {
    let lookup = MemoryLookup::new();
    let (mut a, mut b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    for device in [&mut a, &mut b] {
        device.stop().await;
        device.images = true;
    }
    b.direction = Direction::SendOnly;
    a.start().await;
    b.start().await;
    a.command(EngineCommand::Init { name: None }).await;
    support::pair_manually(&a, &b, "b").await;
    let png = rclinc_image::encode(30, 20, false, |y, row| {
        row.fill(y as u8);
        Ok(())
    });
    let png = png.unwrap();
    a.clipboard
        .copy_image(png.clone(), Sensitivity::NotSensitive);
    let words = "image 30x20, on another device\n";
    support::eventually(async || run(&b, "history --show").await.1.ends_with(words)).await;
    let entry = &json(&b, "history").await["entries"][0];
    assert_eq!(
        (&entry["length"], &entry["image"]["state"]),
        (&png.len().into(), &"available".into())
    );

    let (ok, output, errors) = run(&b, "copy 1").await;
    assert!(ok, "{errors}");
    let expected = format!(
        "copied {} bytes  {}\n",
        png.len(),
        entry["hash"].as_str().unwrap()
    );
    assert_eq!((output, errors), (expected, String::new()));
    assert_eq!(b.clipboard.image().unwrap().data(), &png);
    let (_, output, _) = run(&b, "history --show").await;
    assert!(output.ends_with("image 30x20\n"), "{output}");
    let status = run(&b, "status").await.1;
    assert!(status.contains("\nimages     on\n"), "{status}");
    tokio::join!(a.stop(), b.stop());
}
