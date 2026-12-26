//! What the user is told if the public DNS service cannot be reached. A place on this
//! computer takes its part.
//!
//! A test binary of its own, because the messages of iroh do not say which endpoint they
//! are about.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use std::process::Stdio;

use rclinc_net::{MemoryLookup, NetConfig, PublicDns};
use support::{Device, PATIENCE, eventually};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    process::Command,
    time::timeout,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

async fn run(device: &Device, command: &str) -> String {
    let mut program = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    program.arg("--data-dir").arg(device.path()).arg(command);
    program
        .env("HOME", device.path())
        .env_remove("XDG_CONFIG_HOME");
    program.stdin(Stdio::null()).kill_on_drop(true);
    let output = timeout(PATIENCE, program.output()).await.unwrap().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[tokio::test]
async fn the_user_is_told_if_the_public_dns_service_is_blocked() {
    const HINT: &str = "public     NOT REACHABLE";
    let public_dns = PublicDns::default();
    tracing_subscriber::registry()
        .with(public_dns.layer())
        .init();
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    // Nobody listens there any more.
    drop(server);
    let mut device = Device::with_network(NetConfig {
        dns: true,
        dns_server: Some(format!("http://{address}/pkarr")),
        public_dns: public_dns.clone(),
        ..NetConfig::loopback(MemoryLookup::new())
    })
    .await;
    if public_dns.is_reached().is_none() {
        assert!(!run(&device, "status").await.contains(HINT));
    }
    eventually(async || public_dns.is_reached() == Some(false)).await;
    let report = run(&device, "doctor").await;
    assert!(report.contains("warn  dns        this computer CANNOT REACH"));
    assert!(report.contains("ask its IT department first"), "{report}");
    let status = run(&device, "status").await;
    assert!(status.contains(HINT) && status.contains("`rclinc doctor`"));

    let server = TcpListener::bind(address).await.unwrap();
    let answer = tokio::spawn(async move {
        loop {
            let (mut stream, _) = server.accept().await.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).await.unwrap();
            let ok = b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n";
            stream.write_all(ok).await.unwrap();
        }
    });
    eventually(async || public_dns.is_reached() == Some(true)).await;
    let report = run(&device, "doctor").await;
    assert!(report.contains("ok    dns        this device is registered"));
    assert!(!run(&device, "status").await.contains(HINT));
    answer.abort();
    device.stop().await;
}
