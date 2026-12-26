//! Whole devices made of nothing but the compiled program: one process per
//! daemon and one per command.
//!
//! Every daemon gets a `config.toml` without clipboard, notifications, DNS and relays, bound
//! to loopback. That leaves two ways to find each other: addresses given by hand, and
//! mDNS. The test with mDNS needs multicast and is ignored by default:
//!
//! ```text
//! RCLINC_MULTICAST=1 cargo test -p rclinc-daemon --test program -- --ignored
//! ```
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs::{self, File},
    io::{Seek, SeekFrom},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use rclinc_clipboard::platform;
use rclinc_daemon::DataDir;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    time::{Instant, timeout},
};

/// Nothing in these tests may take longer.
const PATIENCE: Duration = Duration::from_secs(30);

/// How soon two devices must be connected after `join`.
const CONNECT_LIMIT: Duration = Duration::from_secs(10);

/// Ends the process when dropped, so a failing test leaves nothing behind.
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Device {
    directory: TempDir,
    daemon: Option<Process>,
}

impl Device {
    /// Prepares the directory. Must happen before any daemon starts: without
    /// this file it would use the real clipboard.
    fn new(mdns: bool) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let config = format!(
            "clipboard.backend = \"none\"\n\
             notify.enabled = false\n\
             discovery.dns = false\n\
             discovery.mdns = {mdns}\n\
             relay.mode = \"disabled\"\n\
             network.bind = \"127.0.0.1:0\"\n"
        );
        fs::write(directory.path().join("config.toml"), config).unwrap();
        Self {
            directory,
            daemon: None,
        }
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path().join("test.log")).unwrap()
    }

    /// Starts the daemon like a service does: with its log as standard error, and with
    /// everything it can say in it.
    async fn start_with_log(&mut self, log: File) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command.arg("--data-dir").arg(self.path()).arg("daemon");
        command.env("RCLINC_LOG", "trace");
        command.env("RCLINC_LOG_DEPENDENCIES", "debug");
        command.stdin(Stdio::null()).stdout(Stdio::null());
        self.daemon = Some(Process(command.stderr(log).spawn().unwrap()));
        eventually("daemon start", PATIENCE, async || {
            let output = self.try_run("status --json").await;
            output.contains("\"daemon_running\":true")
        })
        .await;
    }

    /// Starts the daemon and waits until it runs.
    async fn start(&mut self) {
        let log = File::create(self.path().join("test.log")).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command.arg("--data-dir").arg(self.path()).arg("daemon");
        command.env("RCLINC_LOG", "info");
        command.env_remove("RCLINC_LOG_DEPENDENCIES");
        command.stdin(Stdio::null()).stdout(Stdio::null());
        self.daemon = Some(Process(command.stderr(log).spawn().unwrap()));
        eventually("daemon start", PATIENCE, async || {
            self.log().contains("daemon started")
        })
        .await;
    }

    /// Ends the daemon without giving it a chance to tidy up.
    fn kill(&mut self) {
        self.daemon = None;
    }

    /// Runs a command that must succeed and returns its output.
    async fn run(&self, arguments: &str) -> String {
        self.run_with_input(arguments, "").await
    }

    /// Runs a command that may fail, and returns its output without the errors.
    async fn try_run(&self, arguments: &str) -> String {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command.arg("--data-dir").arg(self.path());
        command.args(arguments.split_whitespace());
        command.env_remove("RCLINC_LOG").kill_on_drop(true);
        command.env_remove("RCLINC_LOG_DEPENDENCIES");
        let output = timeout(PATIENCE, command.stdin(Stdio::null()).output());
        String::from_utf8(output.await.unwrap().unwrap().stdout).unwrap()
    }

    async fn run_with_input(&self, arguments: &str, input: &str) -> String {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command.arg("--data-dir").arg(self.path());
        command.args(arguments.split_whitespace());
        command.env_remove("RCLINC_LOG").kill_on_drop(true);
        // The service of whoever runs the tests is not our business.
        command
            .env("HOME", self.path())
            .env_remove("XDG_CONFIG_HOME");
        command.env_remove("RCLINC_LOG_DEPENDENCIES");
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.stderr(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let work = async {
            stdin.write_all(input.as_bytes()).await.unwrap();
            drop(stdin);
            child.wait_with_output().await.unwrap()
        };
        let output = timeout(PATIENCE, work).await.unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{arguments}: {errors}");
        String::from_utf8(output.stdout).unwrap()
    }

    async fn id(&self) -> String {
        self.run("id").await.trim().to_owned()
    }

    /// Id and address, as other devices need them.
    async fn addr(&self) -> String {
        self.run("id --addr")
            .await
            .lines()
            .next()
            .unwrap()
            .to_owned()
    }

    /// Lets `newcomer` enter a code of this device, which is at `address`.
    async fn pair(&self, newcomer: &Device, address: &str) {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rclinc"));
        command
            .arg("--data-dir")
            .arg(self.path())
            .args(["pair", "start"]);
        command.env_remove("RCLINC_LOG").kill_on_drop(true);
        command.env_remove("RCLINC_LOG_DEPENDENCIES");
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        let mut sponsor = command.spawn().unwrap();
        let mut lines = BufReader::new(sponsor.stdout.take().unwrap()).lines();
        let work = async {
            let code = loop {
                let line = lines.next_line().await.unwrap().unwrap();
                if let Some((_, code)) = line.split_once("pair join ") {
                    break code.to_owned();
                }
            };
            newcomer
                .run(&format!("pair join {code} --peer {address}"))
                .await;
            assert!(sponsor.wait().await.unwrap().success());
        };
        timeout(PATIENCE, work).await.unwrap();
    }

    /// Runs a command with `--json` and parses what it prints.
    async fn json(&self, arguments: &str) -> Value {
        let output = self.run(&format!("{arguments} --json")).await;
        let value: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["schema"], 1);
        value
    }

    /// The texts in the history, newest first.
    async fn texts(&self) -> Vec<String> {
        let history = self.json("history --show").await;
        let entries = history["entries"].as_array().unwrap().iter();
        entries
            .map(|entry| entry["text"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn has_text(&self, text: &str) -> bool {
        self.texts().await.iter().any(|known| known == text)
    }

    /// Numbers of members and of those that are connected.
    async fn members(&self) -> (u64, u64) {
        let status = self.json("status").await;
        let number = |name: &str| status[name].as_u64().unwrap();
        (number("members"), number("online"))
    }
}

/// Asks again and again until the answer is yes.
async fn eventually(what: &str, limit: Duration, condition: impl AsyncFn() -> bool) {
    let poll = async {
        let mut interval = tokio::time::interval(Duration::from_millis(50));
        while !condition().await {
            interval.tick().await;
        }
    };
    let reached = timeout(limit, poll).await.is_ok();
    assert!(reached, "waited {limit:?} for: {what}");
}

fn multicast_allowed() -> bool {
    let allowed = std::env::var("RCLINC_MULTICAST").as_deref() == Ok("1");
    if !allowed {
        eprintln!("skipped: RCLINC_MULTICAST is not set to 1");
    }
    allowed
}

/// Lets `newcomer` join through `member` by entering both ids by hand.
async fn join_by_hand(member: &Device, newcomer: &Device, name: &str) {
    let add = format!("peers add {} --name {name}", newcomer.id().await);
    member.run(&add).await;
    newcomer.run(&format!("join {}", member.id().await)).await;
    let joined = Instant::now();
    eventually("connection after join", CONNECT_LIMIT, async || {
        let status = member.json("status").await;
        let mut peers = status["peers"].as_array().unwrap().iter();
        let known = peers.any(|peer| peer["name"] == name && peer["path"] == "direct");
        known && newcomer.json("status").await["peers"][0]["path"] == "direct"
    })
    .await;
    eprintln!("connected {} ms after join", joined.elapsed().as_millis());
}

#[tokio::test]
async fn one_device_works_and_leaves_no_process_behind() {
    let mut device = Device::new(false);
    device.run("init --name alone").await;
    device.start().await;
    let status = device.json("status").await;
    assert_eq!(status["daemon_running"], true);
    assert_eq!(
        status["clipboard"],
        json!({ "backend": "none", "problem": null })
    );
    device.run_with_input("push", "typed in\n").await;
    assert_eq!(device.texts().await, ["typed in\n"]);
    assert!(DataDir::open(device.path()).unwrap().is_err(), "in use");
    assert!(!device.log().contains('\x1b'), "colours in a log file");

    // The operating system releases the lock when the process is gone.
    device.kill();
    assert!(DataDir::open(device.path()).unwrap().is_ok());
    // What a killed daemon leaves behind does not stop the next one.
    device.start().await;
    assert_eq!(device.members().await, (1, 0));
}

async fn connected(a: &Device, b: &Device) {
    let connected = async || a.members().await == (2, 1) && b.members().await == (2, 1);
    eventually("connection", PATIENCE, connected).await;
}

/// The log becomes too long while texts pass through the daemon. It is opened by somebody
/// else, once for appending and once not, which on Windows is always the former.
#[tokio::test]
async fn invariant_s2_neither_log_contains_texts_when_it_starts_over() {
    const MARKER: &str = "xq-marker-7f3a";
    const LIMIT: usize = 5 * 1024 * 1024;
    const HEADING: &str = "check it before you share it";
    for appends in [true, cfg!(windows)] {
        let (mut a, mut b) = (Device::new(false), Device::new(false));
        let path = a.path().join("daemon.log");
        let old_path = a.path().join("daemon.log.1");
        fs::write(&old_path, "the one before").unwrap();
        // Room for not much more than a start.
        let filler = "earlier\n".repeat((LIMIT - 10_000) / 8);
        platform::create_private_file(&path).unwrap();
        fs::write(&path, &filler).unwrap();
        let mut log = File::options()
            .write(true)
            .append(appends)
            .open(&path)
            .unwrap();
        log.seek(SeekFrom::End(0)).unwrap();
        a.run("init --name a").await;
        a.start_with_log(log).await;
        b.start().await;
        let address = a.addr().await;
        a.pair(&b, &address).await;
        connected(&a, &b).await;
        // Until there is a new log, and a few more.
        let started = Instant::now();
        let (mut texts, mut remaining) = (0, 3);
        while remaining > 0 {
            assert!(started.elapsed() < PATIENCE, "the log does not start over");
            if fs::metadata(&path).unwrap().len() < LIMIT as u64 / 2 {
                remaining -= 1;
            }
            texts += 1;
            let (from, to) = if texts % 2 == 0 { (&a, &b) } else { (&b, &a) };
            let text = format!("{MARKER} {texts}");
            from.run_with_input("push", &text).await;
            eventually("text", PATIENCE, async || to.has_text(&text).await).await;
        }
        a.run("clear").await;
        a.kill();

        println!("{texts} texts, {:?}", started.elapsed());
        let (new, old) = (fs::read(&path).unwrap(), fs::read(&old_path).unwrap());
        let (new, old) = (String::from_utf8_lossy(&new), String::from_utf8_lossy(&old));
        assert!(new.lines().next().unwrap().contains(HEADING), "{appends}");
        assert!(!new.contains('\0') && !new.contains("earlier"));
        let rest = old.strip_prefix(&filler).unwrap();
        assert!(rest.lines().next().unwrap().contains(HEADING));
        assert!(!old.contains("the one before") && old.len() <= LIMIT);
        let start = [rest, &*new].concat().matches("daemon started").count();
        assert_eq!(start, 1, "nothing is lost");
        assert!(!new.contains(MARKER) && !old.contains(MARKER));
        for path in [&path, &old_path] {
            assert!(platform::is_private(path).unwrap(), "{}", path.display());
        }
    }
}

/// A revoked device gets a new identity and joins again.
#[tokio::test]
async fn a_revoked_device_can_start_over() {
    let (mut a, mut b) = (Device::new(false), Device::new(false));
    a.run("init --name a").await;
    a.start().await;
    b.start().await;
    let address = a.addr().await;
    a.pair(&b, &address).await;
    connected(&a, &b).await;
    let old = b.id().await;
    a.run(&format!("revoke {old}")).await;
    eventually("revoked", PATIENCE, async || a.members().await == (1, 0)).await;

    let config = fs::read(b.path().join("config.toml")).unwrap();
    let done = b.run("reset --yes").await;
    assert!(done.contains(&format!("rclinc revoke {old}\n")), "{done}");
    // It has ended on its own.
    let mut daemon = b.daemon.take().unwrap();
    assert!(daemon.0.wait().unwrap().success());
    assert!(b.log().contains("daemon stopped"));
    assert_eq!(fs::read(b.path().join("config.toml")).unwrap(), config);
    assert!(!b.path().join("identity.key").exists());
    assert!(!b.path().join("state").exists());

    b.start().await;
    assert_ne!(b.id().await, old);
    a.pair(&b, &address).await;
    connected(&a, &b).await;
    for (from, to, text) in [(&a, &b, "to the new one"), (&b, &a, "from it")] {
        from.run_with_input("push", text).await;
        eventually(text, PATIENCE, async || to.has_text(text).await).await;
    }
}

// Ignored: needs a network interface that passes multicast.
#[tokio::test]
#[ignore = "needs multicast; set RCLINC_MULTICAST=1"]
async fn three_devices_from_pairing_to_revocation() {
    if !multicast_allowed() {
        return;
    }
    let mut devices = [Device::new(true), Device::new(true), Device::new(true)];
    devices[0].run("init --name a").await;
    for device in &mut devices {
        device.start().await;
    }
    let [a, b, c] = &mut devices;
    join_by_hand(a, b, "b").await;
    join_by_hand(a, c, "c").await;
    synchronise_and_revoke(devices).await;
}

/// Without multicast, DNS and relay, addresses are the only way to find each other.
#[tokio::test]
async fn three_devices_need_nothing_but_addresses() {
    let mut devices = [Device::new(false), Device::new(false), Device::new(false)];
    devices[0].run("init --name a").await;
    for device in &mut devices {
        device.start().await;
    }
    let [a, b, c] = &devices;
    let [a_addr, b_addr, c_addr] = [a.addr().await, b.addr().await, c.addr().await];
    // One device joins by hand, the other with a code.
    a.run(&format!("peers add {b_addr} --name b")).await;
    b.run(&format!("join {a_addr}")).await;
    a.pair(c, &a_addr).await;
    // B and C have not connected to each other, but B has to know that C is a member.
    // It learns that from A, some time after C has joined.
    eventually("news of the third device", PATIENCE, async || {
        b.members().await.0 == 3
    })
    .await;
    let (id, address) = c_addr.split_once('@').unwrap();
    b.run(&format!("peers set-addr {id} {address}")).await;
    let peers = b.json("peers").await;
    let mut peers = peers["peers"].as_array().unwrap().iter();
    assert!(peers.any(|peer| peer["id"] == id && peer["address"] == address));
    for device in [a, b, c] {
        eventually("everybody connected", PATIENCE, async || {
            device.members().await == (3, 2)
        })
        .await;
    }
    synchronise_and_revoke(devices).await;
}

/// Sends texts between three connected devices, restarts one and then revokes it.
async fn synchronise_and_revoke(mut devices: [Device; 3]) {
    let [a, b, c] = &mut devices;
    a.run_with_input("push", "from a\n").await;
    for device in [&*b, &*c] {
        eventually("first text", PATIENCE, async || {
            device.has_text("from a\n").await
        })
        .await;
    }

    // The history is only in memory, so a restarted daemon asks for it.
    b.kill();
    b.start().await;
    eventually("history after a restart", PATIENCE, async || {
        b.has_text("from a\n").await
    })
    .await;

    a.run(&format!("revoke {}", b.id().await)).await;
    eventually("news of the revocation", PATIENCE, async || {
        b.json("status").await["group"] == "revoked"
    })
    .await;
    a.run_with_input("push", "after the revocation").await;
    eventually("text after the revocation", PATIENCE, async || {
        c.has_text("after the revocation").await
    })
    .await;
    assert!(!b.has_text("after the revocation").await);
    assert_eq!(a.members().await, (2, 1));
}
