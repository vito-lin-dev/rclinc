//! Nodes inside this process, asked without the control channel, the way the app for phones
//! does it.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{sync::Arc, time::Duration};

use rclinc_client::{Client, ClientError, GroupReport, ImageState, PairingReport, Topic};
use rclinc_clipboard::{MockClipboard, notify::MockNotifier};
use rclinc_core::{
    Command, DeviceName, Direction, Image, PeerAddr, Selection, Sensitivity, v2::DeviceKind,
};
use rclinc_net::{MemoryLookup, NetConfig};
use rclinc_node::{DataDir, Node, NodeSetup};
use tempfile::TempDir;
use tokio::time::timeout;

/// Nothing here may take longer.
const PATIENCE: Duration = Duration::from_secs(30);

struct Device {
    directory: TempDir,
    clipboard: MockClipboard,
    node: Node,
    client: Client,
}

impl Device {
    async fn new(kind: DeviceKind, lookup: &MemoryLookup) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let clipboard = MockClipboard::new();
        let backend = clipboard.clone();
        let setup = NodeSetup {
            kind,
            data_dir: Arc::new(DataDir::open(directory.path()).unwrap().unwrap()),
            clipboard: Box::new(move |on_change| backend.backend(on_change)),
            network: NetConfig::loopback(lookup.clone()),
            direction: Direction::default(),
            images: true,
            notifier: Box::new(MockNotifier::default()),
        };
        let node = Node::start(setup).await.unwrap();
        lookup.set_endpoint_info(node.address());
        let client = node.client();
        Self {
            directory,
            clipboard,
            node,
            client,
        }
    }
}

async fn eventually(condition: impl AsyncFn() -> bool) {
    let poll = async {
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        while !condition().await {
            interval.tick().await;
        }
    };
    timeout(PATIENCE, poll).await.unwrap();
}

/// A computer and a phone that has entered its code.
async fn paired() -> (Device, Device) {
    let lookup = MemoryLookup::new();
    let computer = Device::new(DeviceKind::Desktop, &lookup).await;
    let phone = Device::new(DeviceKind::Phone, &lookup).await;
    let name = DeviceName::new("computer").unwrap();
    let init = Command::Init { name: Some(name) };
    computer.client.execute(init).await.unwrap();
    let code = computer.client.pair_start().await.unwrap();
    let id = computer.client.id().await.unwrap();
    let name = Some(DeviceName::new("phone").unwrap());
    let joined = phone.client.pair_join(code, Some(PeerAddr::from(id)), name);
    assert_eq!(joined.await.unwrap(), id);
    let report = computer.client.pair_status().await.unwrap();
    assert!(matches!(report, PairingReport::Paired { .. }), "{report:?}");
    for device in [&computer, &phone] {
        eventually(async || {
            let status = device.client.status().await.unwrap();
            status.group == GroupReport::Member && status.online == 1
        })
        .await;
    }
    (computer, phone)
}

#[tokio::test]
async fn a_node_pairs_and_shares_texts_and_images_without_a_control_channel() {
    let (computer, phone) = paired().await;
    let mut changes = phone.client.subscribe(false).await.unwrap();
    computer
        .clipboard
        .copy("to the phone", Sensitivity::NotSensitive);
    timeout(PATIENCE, phone.clipboard.wait_for("to the phone"))
        .await
        .unwrap();
    let told = async { while changes.next().await.unwrap() != Topic::History {} };
    timeout(PATIENCE, told).await.unwrap();

    phone
        .clipboard
        .copy("to the computer", Sensitivity::NotSensitive);
    timeout(PATIENCE, computer.clipboard.wait_for("to the computer"))
        .await
        .unwrap();

    let png = rclinc_image::encode(3, 2, false, |row, line| {
        line.fill(40 * u8::try_from(row).unwrap());
        Ok(())
    });
    let image = Image::png(3, 2, png.unwrap());
    let hash = image.hash();
    computer
        .clipboard
        .copy_image(image.data().clone(), Sensitivity::NotSensitive);
    timeout(PATIENCE, phone.clipboard.wait_for_image(hash))
        .await
        .unwrap();
    let history = phone.client.history(false).await.unwrap();
    let report = history[0].image.as_ref().unwrap();
    assert_eq!(report.state, ImageState::Here);
    let thumbnail = phone.client.thumbnail(Selection::Number(1)).await.unwrap();
    assert!(thumbnail.is_some());

    // No other program can find the node.
    let from_outside = Client::new(phone.directory.path()).id().await;
    assert!(matches!(from_outside, Err(ClientError::NotRunning)));
}

#[tokio::test]
async fn a_client_notices_that_its_node_has_ended() {
    let device = Device::new(DeviceKind::Phone, &MemoryLookup::new()).await;
    let mut changes = device.client.subscribe(true).await.unwrap();
    assert_eq!(changes.events(), 0);
    timeout(PATIENCE, device.node.stop())
        .await
        .unwrap()
        .unwrap();
    let ended = timeout(PATIENCE, changes.next()).await.unwrap();
    assert!(matches!(ended, Err(ClientError::Broken(_))));
    let gone = device.client.status().await;
    assert!(matches!(gone, Err(ClientError::NotRunning)), "{gone:?}");
    // And the next one can begin.
    assert!(DataDir::open(device.directory.path()).unwrap().is_ok());
}

#[tokio::test]
async fn one_data_directory_has_one_node() {
    let device = Device::new(DeviceKind::Phone, &MemoryLookup::new()).await;
    let second = DataDir::open(device.directory.path()).unwrap();
    let reason = second.unwrap_err().to_string();
    assert_eq!(
        reason,
        "another rclinc is already using this data directory"
    );
    device.client.stop().await.unwrap();
}
