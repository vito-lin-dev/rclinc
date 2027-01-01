//! Images between devices of this version while one with a released version is in the group.
//!
//! `scripts/interop.sh` builds that version and starts this test with `RCLINC_OLD_PROGRAM`. The
//! old daemon is the real program without a clipboard, the others run here with simulated ones.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::{
    path::PathBuf,
    process::{Output, Stdio},
};

use rclinc_client::EventKind;
use rclinc_core::{Command, ContentHash, DeviceId, PeerAddr, Sensitivity};
use rclinc_daemon::control::{Request, Response};
use rclinc_net::MemoryLookup;
use serde_json::Value;
use support::{Device, PATIENCE, eventually, name, pair_manually};
use tempfile::TempDir;
use tokio::{process::Child, time::timeout};

/// The released program with a daemon that runs.
struct Old {
    program: PathBuf,
    directory: TempDir,
    _daemon: Child,
}

impl Old {
    async fn start(program: PathBuf) -> Self {
        Self::start_with(program, "none").await
    }

    async fn start_with(program: PathBuf, backend: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        // Without this, it would use the real clipboard.
        let config = format!(
            "clipboard.backend = \"{backend}\"\n\
             notify.enabled = false\n\
             discovery.dns = false\n\
             discovery.mdns = false\n\
             relay.mode = \"disabled\"\n\
             network.bind = \"127.0.0.1:0\"\n"
        );
        std::fs::write(directory.path().join("config.toml"), config).unwrap();
        let mut daemon = Self::command(&program, &directory, "daemon");
        let daemon = daemon.stderr(Stdio::null()).spawn().unwrap();
        let old = Self {
            program,
            directory,
            _daemon: daemon,
        };
        eventually(async || old.json("status").await["daemon_running"] == true).await;
        old
    }

    fn command(program: &PathBuf, directory: &TempDir, arguments: &str) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(program);
        command
            .env("HOME", directory.path())
            .env_remove("RCLINC_LOG")
            .arg("--data-dir")
            .arg(directory.path())
            .args(arguments.split(' '))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }

    async fn output(&self, arguments: &str) -> Output {
        let output = Self::command(&self.program, &self.directory, arguments).output();
        timeout(PATIENCE, output).await.unwrap().unwrap()
    }

    async fn run(&self, arguments: &str) -> String {
        let output = self.output(arguments).await;
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{arguments}: {errors}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Null if there is no answer yet.
    async fn json(&self, arguments: &str) -> Value {
        let output = self.output(&format!("{arguments} --json")).await;
        serde_json::from_slice(&output.stdout).unwrap_or_default()
    }

    async fn address(&self) -> PeerAddr {
        let addresses = self.run("id --addr").await;
        addresses.lines().next().unwrap().parse().unwrap()
    }

    /// From standard input, like everybody does it.
    async fn push(&self, text: &str) {
        let file = self.directory.path().join("text");
        std::fs::write(&file, text).unwrap();
        let mut command = Self::command(&self.program, &self.directory, "push");
        command.stdin(std::fs::File::open(file).unwrap());
        let status = timeout(PATIENCE, command.status()).await.unwrap().unwrap();
        assert!(status.success());
    }

    async fn texts(&self) -> Vec<String> {
        let history = self.json("history --show").await;
        let entries = history["entries"].as_array().unwrap().iter();
        entries
            .map(|entry| entry["text"].as_str().unwrap().to_owned())
            .collect()
    }
}

async fn address(device: &Device) -> PeerAddr {
    let addresses = match device.request(Request::Diagnose).await {
        Response::Diagnosis(diagnosis) => diagnosis.addresses,
        other => panic!("{other:?}"),
    };
    PeerAddr {
        device: device.id().await,
        address: Some(addresses[0]),
    }
}

fn with_address(address: PeerAddr) -> String {
    format!("{}@{}", address.device, address.address.unwrap())
}

/// The protocol that `device` speaks with `other`, once they are connected.
async fn protocol(device: &Device, other: DeviceId) -> u16 {
    let connected = async || {
        let peers = device.peers().await;
        let mut peers = peers.iter().filter(|peer| peer.id == other);
        peers
            .next()
            .and_then(|peer| Some(peer.about.as_ref()?.protocol))
    };
    eventually(async || connected().await.is_some()).await;
    connected().await.unwrap()
}

#[tokio::test]
#[ignore = "started by scripts/interop.sh, which builds the old version"]
async fn images_pass_by_an_older_version_without_disturbing_it() {
    let program = std::env::var_os("RCLINC_OLD_PROGRAM").expect("the path of the old program");
    for old_founds in [true, false] {
        let old = Old::start(PathBuf::from(&program)).await;
        let lookup = MemoryLookup::new();
        let (mut a, mut b) = (Device::new(&lookup).await, Device::new(&lookup).await);
        for device in [&mut a, &mut b] {
            device.stop().await;
            device.images = true;
            device.start().await;
        }
        let (old_address, a_address) = (old.address().await, address(&a).await);
        if old_founds {
            old.run("init --name old").await;
            let added = format!("peers add {} --name a", with_address(a_address));
            old.run(&added).await;
            a.command(Command::Join(old_address)).await;
        } else {
            a.command(Command::Init { name: None }).await;
            a.command(Command::AddMember {
                device: old_address,
                name: name("old"),
            })
            .await;
            old.run(&format!("join {}", with_address(a_address))).await;
        }
        assert_eq!(protocol(&a, old_address.device).await, 1);
        pair_manually(&a, &b, "b").await;
        assert_eq!(protocol(&b, a_address.device).await, 2);
        // They cannot find each other by themselves here.
        let known = |member: &rclinc_client::PeerReport| member.id == old_address.device;
        eventually(async || b.peers().await.iter().any(known)).await;
        let PeerAddr { device, address } = old_address;
        b.command(Command::SetAddress { device, address }).await;
        assert_eq!(protocol(&b, old_address.device).await, 1);

        // An image from each of the new ones, and a text from everybody.
        for (number, (from, to)) in [(&a, &b), (&b, &a)].into_iter().enumerate() {
            let picture = rclinc_image::encode(40, 30, false, |y, row| {
                row.fill(y as u8 * 7 + number as u8);
                Ok(())
            });
            let picture = picture.unwrap();
            let hash = ContentHash::of_bytes(picture.as_bytes());
            from.clipboard
                .copy_image(picture.clone(), Sensitivity::NotSensitive);
            let arrived = to.clipboard.wait_for_image(hash);
            timeout(PATIENCE, arrived).await.unwrap();
            assert_eq!(to.clipboard.image().unwrap().data(), &picture);

            let text = format!("a text from new device {number}");
            from.clipboard.copy(&text, Sensitivity::NotSensitive);
            to.wait_for_text(&text).await;
            eventually(async || old.texts().await.contains(&text)).await;
            let text = format!("text {number} from the old one");
            old.push(&text).await;
            a.wait_for_text(&text).await;
            b.wait_for_text(&text).await;
        }
        let expected = [
            Some("text 1 from the old one"),
            Some("a text from new device 1"),
            None,
            Some("text 0 from the old one"),
            Some("a text from new device 0"),
            None,
        ];
        for device in [&a, &b] {
            let history = device.history().await;
            let texts = history.iter().map(|entry| entry.text.as_ref());
            let texts: Vec<_> = texts.map(|text| text.map(|text| text.as_str())).collect();
            assert_eq!(texts, expected);
            assert_eq!(device.clipboard.image_writes().len(), 1);
        }
        // The old one has the texts in the same order and knows nothing of the images.
        let texts: Vec<_> = expected.into_iter().flatten().collect();
        assert_eq!(old.texts().await, texts);

        // Nobody thinks that anybody else has broken the protocol (S30).
        let events = old.run("events --json").await;
        assert!(events.contains("joined, introduced by"), "{events}");
        for complaint in [
            "closed the connection",
            "membership records",
            "history item",
            "version",
        ] {
            assert!(!events.to_lowercase().contains(complaint), "{events}");
        }
        let members = [old_address.device, a_address.device, b.id().await];
        for device in [&a, &b] {
            for event in device.events().await {
                let is_fine = match &event.kind {
                    EventKind::DeviceJoined { .. } | EventKind::ThisDeviceJoined => true,
                    // A new member may knock before the news of its joining has arrived.
                    EventKind::StrangerRefused { device } => members.contains(&device.id),
                    _ => false,
                };
                assert!(is_fine, "{event:?}");
            }
        }
        tokio::join!(a.stop(), b.stop());
    }
}

/// Puts a PNG file into the clipboard of the virtual screen, or reads it from there.
async fn xclip(arguments: &str, file: &std::path::Path) -> Vec<u8> {
    let mut command = tokio::process::Command::new("xclip");
    command
        .args(["-selection", "clipboard", "-t", "image/png", arguments])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if arguments == "-i" {
        // It goes on in the background, so its output must not be waited for.
        let status = command.arg(file).status();
        assert!(timeout(PATIENCE, status).await.unwrap().unwrap().success());
        return Vec::new();
    }
    let output = command.stdout(Stdio::piped()).output();
    timeout(PATIENCE, output).await.unwrap().unwrap().stdout
}

/// With `RCLINC_OLD_CLIPBOARD=x11`, the old program has a clipboard, which has to be that of a
/// virtual screen, and images go there and back. Without, it is a device that takes no images.
#[tokio::test]
#[ignore = "started by scripts/interop.sh, which builds the old version"]
async fn images_go_to_and_from_an_older_version_that_knows_them() {
    let program = std::env::var_os("RCLINC_OLD_PROGRAM").expect("the path of the old program");
    let backend = std::env::var("RCLINC_OLD_CLIPBOARD").unwrap_or("none".to_owned());
    assert!(["none", "x11"].contains(&backend.as_str()));
    for old_founds in [true, false] {
        let old = Old::start_with(PathBuf::from(&program), &backend).await;
        let status = old.json("status").await;
        assert_eq!(status["clipboard"]["backend"], backend.as_str(), "{status}");
        let mut new = Device::new(&MemoryLookup::new()).await;
        new.stop().await;
        new.images = true;
        new.start().await;
        let (old_address, new_address) = (old.address().await, address(&new).await);
        if old_founds {
            old.run("init --name old").await;
            let added = format!("peers add {} --name new", with_address(new_address));
            old.run(&added).await;
            new.command(Command::Join(old_address)).await;
        } else {
            new.command(Command::Init { name: None }).await;
            let (device, name) = (old_address, name("old"));
            new.command(Command::AddMember { device, name }).await;
            old.run(&format!("join {}", with_address(new_address)))
                .await;
        }
        assert_eq!(protocol(&new, old_address.device).await, 2);

        let picture = |seed: u8| {
            let encoded = rclinc_image::encode(300, 200, false, |y, row| {
                for (x, byte) in row.iter_mut().enumerate() {
                    *byte = (x as u8 ^ y as u8).wrapping_mul(seed);
                }
                Ok(())
            });
            encoded.unwrap()
        };
        let (ours, theirs) = (picture(3), picture(5));
        let hashes = [&theirs, &ours].map(|png| ContentHash::of_bytes(png.as_bytes()));
        new.clipboard
            .copy_image(ours.clone(), Sensitivity::NotSensitive);
        let file = old.directory.path().join("picture.png");
        if backend == "x11" {
            let arrived = async || xclip("-o", &file).await == ours.as_bytes();
            eventually(arrived).await;
            std::fs::write(&file, theirs.as_bytes()).unwrap();
            xclip("-i", &file).await;
            let arrived = new.clipboard.wait_for_image(hashes[0]);
            timeout(PATIENCE, arrived).await.unwrap();
            assert_eq!(new.clipboard.image().unwrap().data(), &theirs);
        }
        new.clipboard.copy("from new", Sensitivity::NotSensitive);
        eventually(async || old.json("status").await["history_length"] != 0).await;
        old.push("from old").await;
        new.wait_for_text("from old").await;

        let here = new.history().await.into_iter();
        let here: Vec<_> = here.map(|entry| entry.hash).collect();
        let there = async || {
            let history = old.json("history").await;
            let entries = history["entries"].as_array().unwrap().iter();
            let hashes = entries.map(|entry| entry["hash"].as_str().unwrap().to_owned());
            hashes.collect::<Vec<_>>()
        };
        if backend == "x11" {
            // Each image is there once, in the same place.
            assert_eq!(here[2..], hashes.map(|hash| hash.short()));
            eventually(async || there().await == here).await;
        } else {
            assert_eq!(here[2..], [hashes[1].short()]);
            eventually(async || there().await == here[..2]).await;
        }
        let events = old.run("events --json").await.to_lowercase();
        for complaint in ["closed the connection", "history item", "version"] {
            assert!(!events.contains(complaint), "{events}");
        }
        for event in new.events().await {
            let is_fine = match &event.kind {
                EventKind::DeviceJoined { .. } | EventKind::ThisDeviceJoined => true,
                // It may knock before the news of its joining has arrived.
                EventKind::StrangerRefused { device } => device.id == old_address.device,
                _ => false,
            };
            assert!(is_fine, "{event:?}");
        }
        new.stop().await;
    }
}
