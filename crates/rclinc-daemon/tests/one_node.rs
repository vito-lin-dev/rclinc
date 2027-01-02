//! A daemon and a node in another program must never use the same key at the same time.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use rclinc_clipboard::{NoClipboard, notify::MockNotifier};
use rclinc_core::{Direction, v2::DeviceKind};
use rclinc_net::{MemoryLookup, NetConfig};
use rclinc_node::{DataDir, Node, NodeSetup};
use tempfile::TempDir;

const PATIENCE: Duration = Duration::from_secs(30);

/// Ends the process when dropped, so a failing test leaves nothing behind.
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Without this file, a daemon would use the real clipboard.
fn directory() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    let config = "clipboard.backend = \"none\"\nnotify.enabled = false\n\
                  discovery.dns = false\ndiscovery.mdns = false\n\
                  relay.mode = \"disabled\"\nnetwork.bind = \"127.0.0.1:0\"\n";
    fs::write(directory.path().join("config.toml"), config).unwrap();
    directory
}

fn rclinc(directory: &Path, command_name: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(directory).arg(command_name);
    command.env_remove("RCLINC_LOG").stdin(Stdio::null());
    command.env_remove("RCLINC_LOG_DEPENDENCIES");
    command
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_says_why_it_does_not_start_next_to_a_node() {
    let directory = directory();
    let node = Node::start(NodeSetup {
        kind: DeviceKind::Phone,
        data_dir: Arc::new(DataDir::open(directory.path()).unwrap().unwrap()),
        clipboard: Box::new(|_| Box::new(NoClipboard)),
        network: NetConfig::loopback(MemoryLookup::new()),
        direction: Direction::default(),
        images: true,
        notifier: Box::new(MockNotifier::default()),
    });
    let node = node.await.unwrap();
    let Output { status, stderr, .. } = rclinc(directory.path(), "daemon").output().unwrap();
    assert!(!status.success());
    let reason = String::from_utf8(stderr).unwrap();
    assert!(
        reason.contains("a daemon is already running for"),
        "{reason}"
    );
    assert!(node.client().status().await.is_ok());
    node.stop().await.unwrap();
}

#[test]
fn a_node_gets_a_reason_next_to_a_daemon() {
    let directory = directory();
    let mut daemon = rclinc(directory.path(), "daemon");
    daemon.stdout(Stdio::null()).stderr(Stdio::null());
    let daemon = Process(daemon.spawn().unwrap());
    let start = Instant::now();
    let is_running = || {
        let status = rclinc(directory.path(), "status").arg("--json").output();
        let status = String::from_utf8(status.unwrap().stdout).unwrap();
        status.contains("\"daemon_running\":true")
    };
    while !is_running() {
        assert!(start.elapsed() < PATIENCE, "the daemon does not start");
    }
    let refused = DataDir::open(directory.path()).unwrap().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "another rclinc is already using this data directory"
    );
    drop(daemon);
}
