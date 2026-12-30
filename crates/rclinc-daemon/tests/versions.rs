//! What the user sees when another device uses a version of rclinc that does not go together
//! with this one.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

mod support;

use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, endpoint::presets};
use rclinc_client::{EventKind, Request, Response};
use rclinc_core::{
    ByeReason, Hello, Message, PROTOCOL_VERSION, SYNC_ALPN, Sensitivity, VersionGap,
};
use rclinc_net::MemoryLookup;
use serde_json::Value;
use support::{Device, PATIENCE, eventually, name, pair_manually};
use tokio::{process::Command, time::timeout};

/// Two devices, and how they find each other.
async fn devices() -> (Device, Device, MemoryLookup) {
    let lookup = MemoryLookup::new();
    let (a, b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    let init = rclinc_core::Command::Init {
        name: Some(name("old")),
    };
    a.command(init).await;
    pair_manually(&a, &b, "new").await;
    (a, b, lookup)
}

/// Another program with the key of `device`, which offers `protocol`.
async fn pretend(device: &Device, protocol: &[u8]) -> Endpoint {
    let key = std::fs::read(device.path().join("identity.key")).unwrap();
    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&key.try_into().unwrap()))
        .alpns(vec![protocol.to_vec()])
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0")
        .unwrap();
    endpoint.bind().await.unwrap()
}

/// What `rclinc` says about the devices of `device`.
async fn rclinc(device: &Device, arguments: &str) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rclinc"));
    command.arg("--data-dir").arg(device.path());
    let output = command.args(arguments.split(' ')).output();
    let output = timeout(PATIENCE, output).await.unwrap().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

async fn json(device: &Device, arguments: &str) -> Value {
    serde_json::from_str(&rclinc(device, arguments).await).unwrap()
}

async fn gap(device: &Device, other: &str) -> Option<VersionGap> {
    let peers = device.peers().await.into_iter();
    let mut peers = peers.filter(|peer| peer.name.as_str() == other);
    peers.next().unwrap().version_gap
}

/// All of the events about another version, by whether they were told before.
async fn told(device: &Device) -> Vec<bool> {
    let events = device.events().await.into_iter();
    let events = events.filter_map(|event| match event.kind {
        EventKind::OtherVersion { is_repeated, .. } => Some(is_repeated),
        _ => None,
    });
    events.collect()
}

fn notices(device: &Device) -> usize {
    let title = "A device uses another version of rclinc";
    let notices = device.notifier.notices().into_iter();
    notices.filter(|notice| notice.title == title).count()
}

/// Checks everything that names the device called "new".
async fn is_shown(device: &Device, gap: &str, words: &str) {
    for command in ["peers", "status"] {
        let text = rclinc(device, command).await;
        let line = text.lines().find(|line| line.contains(" new ")).unwrap();
        assert!(line.contains(words), "{command}: {text}");
        let value = json(device, &format!("{command} --json")).await;
        let peers = value["peers"].as_array().unwrap();
        let find = |name: &str| peers.iter().find(|peer| peer["name"] == name);
        assert_eq!(find("new").unwrap()["other_version"], gap, "{value}");
        if let Some(own) = find("old") {
            assert_eq!(own["other_version"], Value::Null);
        }
    }
    let report = json(device, "doctor --json").await;
    let mut checks = report["checks"].as_array().unwrap().iter();
    let check = checks.find(|check| check["check"] == "members").unwrap();
    assert_eq!(check["level"], "fail");
    assert!(check["text"].as_str().unwrap().contains("new ("), "{check}");
}

/// Everything is as if nothing had happened.
async fn works_again(a: &Device, b: &Device) {
    eventually(async || gap(a, "new").await.is_none()).await;
    a.wait_for_status(|status| status.online == 1).await;
    a.clipboard.copy("hello", Sensitivity::NotSensitive);
    b.wait_for_text("hello").await;
    let text = rclinc(a, "peers").await;
    assert!(!text.contains("VERSION"), "{text}");
}

#[tokio::test]
async fn a_device_that_speaks_other_protocols_is_named_until_it_is_updated() {
    let (mut a, mut b, lookup) = devices().await;
    b.stop().await;
    let other = pretend(&b, b"rclinc/sync/9").await;
    lookup.set_endpoint_info(other.addr());
    let accept = async {
        while let Some(incoming) = other.accept().await {
            assert!(incoming.await.is_err());
        }
    };
    tokio::select! {
        () = eventually(async || gap(&a, "new").await == Some(VersionGap::Other)) => {}
        () = accept => unreachable!("the endpoint stays open"),
    }
    is_shown(&a, "unknown", "OTHER VERSION of rclinc").await;
    assert_eq!(told(&a).await, [false]);
    eventually(async || notices(&a) == 1).await;
    // It is still the reason while the device is switched off.
    other.close().await;
    assert_eq!(gap(&a, "new").await, Some(VersionGap::Other));

    b.start().await;
    works_again(&a, &b).await;
    tokio::join!(a.stop(), b.stop());
}

/// Connects to `to` as another version would, says hello, and returns what came back until the
/// end.
async fn greet(from: &Endpoint, to: &Device) -> Vec<Message> {
    let Response::Addresses { device, addresses } = to.request(Request::Addresses).await else {
        panic!("no addresses");
    };
    let id = EndpointId::from_bytes(device.as_bytes()).unwrap();
    let address = EndpointAddr::new(id).with_ip_addr(addresses[0]);
    let connection = from.connect(address, SYNC_ALPN).await.unwrap();
    let (mut send, mut receive) = connection.open_bi().await.unwrap();
    let hello = Message::Hello(Hello {
        version: PROTOCOL_VERSION + 1,
        name: name("new"),
        counter: 1,
        cleared_up_to: None,
        history: Vec::new(),
        membership: [0; 32],
    });
    send.write_all(&hello.to_frame().unwrap()).await.unwrap();
    let mut messages = Vec::new();
    loop {
        let mut header = [0; 4];
        if receive.read_exact(&mut header).await.is_err() {
            connection.close(0_u32.into(), b"");
            return messages;
        }
        let mut payload = vec![0; u32::from_be_bytes(header).try_into().unwrap()];
        receive.read_exact(&mut payload).await.unwrap();
        messages.push(Message::from_payload(&payload).unwrap());
    }
}

#[tokio::test]
async fn a_newer_greeting_is_answered_as_before_and_named_until_the_device_fits() {
    let (mut a, mut b, _lookup) = devices().await;
    a.clipboard.copy("before", Sensitivity::NotSensitive);
    b.wait_for_text("before").await;
    b.stop().await;
    let other = pretend(&b, SYNC_ALPN).await;
    // Twice, because every attempt to connect finds it out again.
    for _ in 0..2 {
        let answer = timeout(PATIENCE, greet(&other, &a)).await.unwrap();
        // The same as from 0.1.0: a greeting, and a goodbye. Above all, no texts.
        assert!(matches!(
            answer[0],
            Message::Hello(Hello { version: 1, .. })
        ));
        let reason = ByeReason::ProtocolError;
        assert_eq!(answer[1..], [Message::Bye { reason }]);
    }
    eventually(async || gap(&a, "new").await == Some(VersionGap::Newer)).await;
    is_shown(&a, "newer", "NEWER VERSION of rclinc").await;
    assert_eq!(told(&a).await, [false]);
    eventually(async || notices(&a) == 1).await;
    let events = a.events().await;
    let is_violation = |kind: &EventKind| matches!(kind, EventKind::Misbehaved { .. });
    assert!(!events.iter().any(|event| is_violation(&event.kind)));

    assert_eq!(a.texts().await, ["before"]);
    other.close().await;
    b.start().await;
    works_again(&a, &b).await;

    // The user has heard about it today.
    b.stop().await;
    let other = pretend(&b, SYNC_ALPN).await;
    timeout(PATIENCE, greet(&other, &a)).await.unwrap();
    eventually(async || told(&a).await == [false, true]).await;
    assert_eq!(notices(&a), 1);
    other.close().await;
    a.stop().await;
}
