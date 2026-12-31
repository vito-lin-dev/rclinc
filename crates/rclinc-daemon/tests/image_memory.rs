//! How much memory a daemon needs for images. Alone in its file, because it looks at the whole
//! process. The device that the images come from is another process.
//!
//! Prints the numbers with `-- --nocapture`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

#[path = "../../rclinc-net/tests/support/mod.rs"]
mod node;
mod support;

use std::{
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use node::Node;
use rclinc_core::{
    Command, ContentHash, DeviceName, Image, ImageData, Input, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS,
    MAX_STORED_BYTES, PeerAddr, Sensitivity,
};
use rclinc_net::MemoryLookup;
use support::Device;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    time::timeout,
};

/// Making a large image takes a few seconds without optimisation.
const PATIENCE: Duration = Duration::from_secs(120);

/// Set for the other process.
const OTHER: &str = "RCLINC_TEST_IMAGE_SOURCE";

/// Almost the largest file: noise cannot be compressed.
fn noise(seed: u64) -> (u32, u32, ImageData) {
    let (width, height) = (2048, 2700);
    let mut state = seed;
    let png = rclinc_image::encode(width, height, false, |_, row| {
        for bytes in row.chunks_mut(8) {
            // xorshift
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            bytes.copy_from_slice(&state.to_le_bytes()[..bytes.len()]);
        }
        Ok(())
    });
    (width, height, png.unwrap())
}

/// As many pixels as allowed, which would be 200 MB if anybody unpacked them.
fn vast() -> (u32, u32, ImageData) {
    let width = 8192;
    let height = u32::try_from(MAX_IMAGE_PIXELS / u64::from(width)).unwrap();
    let png = rclinc_image::encode(width, height, false, |y, row| {
        for (x, byte) in row.iter_mut().enumerate() {
            *byte = (x as u32 ^ y) as u8;
        }
        Ok(())
    });
    (width, height, png.unwrap())
}

/// Resident memory of this process in bytes.
fn memory() -> u64 {
    let ps = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let kilobytes: u64 = String::from_utf8(ps.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    kilobytes * 1024
}

fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1024.0 / 1024.0
}

/// The other process: a member that copies an image whenever it is told to.
#[tokio::test]
#[ignore = "started by the other test"]
async fn image_source() {
    if std::env::var_os(OTHER).is_none() {
        return;
    }
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut node = Node::start(7, &MemoryLookup::new()).await;
    node.engine.set_images(true);
    node.command(Command::Init { name: None });
    let member = node.engine.id();
    let address = node.network.addresses()[0];
    // The test harness writes to the standard output as well.
    println!("\nmember {member} {address}");
    let mut number = 0;
    loop {
        let line = tokio::select! {
            line = lines.next_line() => line.unwrap(),
            () = node.next() => continue,
        };
        let Some(line) = line else {
            return;
        };
        if let Some(device) = line.strip_prefix("device ") {
            node.command(Command::AddMember {
                device: PeerAddr::from(device.parse::<rclinc_core::DeviceId>().unwrap()),
                name: DeviceName::new("daemon").unwrap(),
            });
            println!("\nready");
            continue;
        }
        number += 1;
        let make = move || {
            if line == "vast" {
                vast()
            } else {
                noise(number)
            }
        };
        let making = tokio::task::spawn_blocking(make);
        let (width, height, png) = making.await.unwrap();
        let image = Image::png(width, height, png);
        println!("\nimage {} {}", image.hash().short(), image.data().len());
        let actions = node.engine.handle(Input::ImageCopied {
            image,
            sensitivity: Sensitivity::NotSensitive,
        });
        node.run(actions);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_daemon_full_of_images_stays_small() {
    let mut source = tokio::process::Command::new(std::env::current_exe().unwrap())
        .args(["image_source", "--exact", "--ignored", "--nocapture"])
        .env(OTHER, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut input = source.stdin.take().unwrap();
    let mut output = BufReader::new(source.stdout.take().unwrap()).lines();
    let mut answer = async |word: &str| -> Vec<String> {
        let line = async {
            loop {
                let line = output.next_line().await.unwrap().unwrap();
                let words: Vec<_> = line.split(' ').map(str::to_owned).collect();
                if words[0] == word {
                    return words;
                }
            }
        };
        timeout(PATIENCE, line).await.unwrap()
    };

    let mut device = Device::new(&MemoryLookup::new()).await;
    device.stop().await;
    device.images = true;
    device.start().await;
    let member = answer("member").await;
    let id = device.id().await;
    let line = format!("device {id}\n");
    input.write_all(line.as_bytes()).await.unwrap();
    answer("ready").await;
    device
        .command(Command::Join(PeerAddr {
            device: member[1].parse().unwrap(),
            address: Some(member[2].parse().unwrap()),
        }))
        .await;
    device
        .wait_for_status(|status| status.peers.iter().any(|peer| peer.online == Some(true)))
        .await;
    let baseline = memory();

    let peak = Arc::new(AtomicU64::new(baseline));
    let is_over = Arc::new(AtomicBool::new(false));
    let watcher = std::thread::spawn({
        let (peak, is_over) = (peak.clone(), is_over.clone());
        move || {
            while !is_over.load(Ordering::Relaxed) {
                peak.fetch_max(memory(), Ordering::Relaxed);
            }
        }
    });
    let mut size = 0;
    // Twenty in a row, three times as much as a device keeps.
    for kind in std::iter::repeat_n("noise", 19).chain(["vast"]) {
        input
            .write_all(format!("{kind}\n").as_bytes())
            .await
            .unwrap();
        let image = answer("image").await;
        let bytes: usize = image[2].parse().unwrap();
        let started = Instant::now();
        let is_there = |hash: ContentHash| hash.short() == image[1];
        let arrived = async {
            while !device
                .clipboard
                .image()
                .is_some_and(|it| is_there(it.hash()))
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(PATIENCE, arrived).await.unwrap();
        size += bytes;
        device.clipboard.forget_image_writes();
        println!(
            "{kind}: {:.1} MiB in {:?}, now {:.1} MiB",
            megabytes(bytes as u64),
            started.elapsed(),
            megabytes(memory())
        );
        assert!(bytes <= MAX_IMAGE_BYTES);
        if kind == "noise" {
            assert!(bytes > MAX_IMAGE_BYTES - 512 * 1024, "{bytes}");
        }
    }
    is_over.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    let peak = peak.load(Ordering::Relaxed);
    println!(
        "before {:.1} MiB, at most {:.1} MiB, with {:.1} of {:.1} MiB of images",
        megabytes(baseline),
        megabytes(peak),
        megabytes(size as u64),
        megabytes(MAX_STORED_BYTES as u64),
    );
    assert!(peak - baseline <= 100 * 1024 * 1024, "{baseline} {peak}");
    drop(input);
    timeout(PATIENCE, source.wait()).await.unwrap().unwrap();
    device.stop().await;
}
