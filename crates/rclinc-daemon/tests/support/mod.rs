//! Complete daemons with simulated clipboards, talking over loopback.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions
#![allow(dead_code)] // every test binary uses a different subset

use std::{path::Path, time::Duration};

use rclinc_clipboard::{MockClipboard, notify::MockNotifier};
use rclinc_core::{Command, DeviceId, DeviceName, Direction, PairingCode};
use rclinc_daemon::{
    Daemon, DaemonSetup, DataDir,
    control::{
        self, HistoryReport, LoggedEvent, PairingReport, PeerReport, Request, Response,
        StatusReport,
    },
};
use rclinc_net::{MemoryLookup, NetConfig};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

pub const MARKER: &str = "RCLINC_TEST_MARKER_";

/// Nothing in these tests may take longer.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// A device whose daemon can be stopped and started again.
pub struct Device {
    pub directory: TempDir,
    pub clipboard: MockClipboard,
    pub direction: Direction,
    pub images: bool,
    pub notifier: MockNotifier,
    network: NetConfig,
    daemon: Option<Daemon>,
}

impl Device {
    pub async fn new(lookup: &MemoryLookup) -> Self {
        Self::with_network(NetConfig::loopback(lookup.clone())).await
    }

    pub async fn with_network(network: NetConfig) -> Self {
        let mut device = Self {
            directory: tempfile::tempdir().unwrap(),
            clipboard: MockClipboard::new(),
            direction: Direction::default(),
            images: false,
            notifier: MockNotifier::default(),
            network,
            daemon: None,
        };
        device.start().await;
        device
    }

    pub async fn start(&mut self) {
        let clipboard = self.clipboard.clone();
        let setup = DaemonSetup {
            data_dir: self.open_data_dir().await,
            clipboard: Box::new(move |on_change| clipboard.backend(on_change)),
            network: self.network.clone(),
            direction: self.direction,
            images: self.images,
            notifier: Box::new(self.notifier.clone()),
        };
        let daemon = Daemon::start(setup).await.unwrap();
        if let Some(lookup) = &self.network.known_addresses {
            lookup.set_endpoint_info(daemon.address());
        }
        self.daemon = Some(daemon);
    }

    /// A program that another test is starting right now can have the lock of the daemon before
    /// for a moment, because it begins as a copy of this process.
    async fn open_data_dir(&self) -> DataDir {
        let open = async {
            loop {
                if let Ok(data_dir) = DataDir::open(self.path()).unwrap() {
                    return data_dir;
                }
                sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(PATIENCE, open).await.unwrap()
    }

    pub async fn stop(&mut self) {
        let daemon = self.daemon.take().unwrap();
        timeout(PATIENCE, daemon.stop()).await.unwrap().unwrap();
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    /// Asks through the real control channel.
    pub async fn request(&self, request: Request) -> Response {
        control::request(self.path(), &request)
            .await
            .unwrap()
            .unwrap()
    }

    pub async fn command(&self, command: Command) {
        let response = self.request(Request::Command(command)).await;
        assert_eq!(response, Response::Done);
    }

    pub async fn id(&self) -> DeviceId {
        match self.request(Request::Id).await {
            Response::Id(id) => id,
            other => panic!("{other:?}"),
        }
    }

    pub async fn open_pairing(&self) -> PairingCode {
        match self.request(Request::PairStart).await {
            Response::PairingCode(code) => code,
            other => panic!("{other:?}"),
        }
    }

    pub async fn enter_code(&self, code: PairingCode, sponsor: DeviceId) -> Response {
        let peer = Some(sponsor.into());
        let name = None;
        self.request(Request::PairJoin { code, peer, name }).await
    }

    pub async fn pairing(&self) -> PairingReport {
        match self.request(Request::PairStatus).await {
            Response::Pairing(report) => report,
            other => panic!("{other:?}"),
        }
    }

    pub async fn status(&self) -> StatusReport {
        match self.request(Request::Status).await {
            Response::Status(status) => *status,
            other => panic!("{other:?}"),
        }
    }

    pub async fn peers(&self) -> Vec<PeerReport> {
        match self.request(Request::Peers).await {
            Response::Peers(peers) => peers,
            other => panic!("{other:?}"),
        }
    }

    pub async fn events(&self) -> Vec<LoggedEvent> {
        match self.request(Request::Events).await {
            Response::Events(events) => events,
            other => panic!("{other:?}"),
        }
    }

    pub async fn history(&self) -> Vec<HistoryReport> {
        match self.request(Request::History { show: true }).await {
            Response::History(history) => history,
            other => panic!("{other:?}"),
        }
    }

    pub async fn texts(&self) -> Vec<String> {
        let history = self.history().await.into_iter();
        let texts = history.filter_map(|entry| entry.text);
        texts.map(|text| text.as_str().to_owned()).collect()
    }

    /// Asks for the status until it is as expected.
    pub async fn wait_for_status(&self, expected: impl Fn(&StatusReport) -> bool) {
        eventually(async || expected(&self.status().await)).await;
    }

    /// Waits until the clipboard contains `text`.
    pub async fn wait_for_text(&self, text: &str) {
        timeout(PATIENCE, self.clipboard.wait_for(text))
            .await
            .unwrap();
    }
}

/// Asks again and again until the answer is yes.
pub async fn eventually(condition: impl AsyncFn() -> bool) {
    let poll = async {
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        while !condition().await {
            interval.tick().await;
        }
    };
    timeout(PATIENCE, poll).await.unwrap();
}

pub fn name(name: &str) -> DeviceName {
    DeviceName::new(name).unwrap()
}

/// Lets `device` into the group of `sponsor` by entering both ids by hand.
pub async fn pair_manually(sponsor: &Device, device: &Device, device_name: &str) {
    let add = Command::AddMember {
        device: device.id().await.into(),
        name: name(device_name),
    };
    sponsor.command(add).await;
    device
        .command(Command::Join(sponsor.id().await.into()))
        .await;
    device.wait_for_status(|status| status.online > 0).await;
}

/// Two paired devices.
pub async fn two_devices() -> (Device, Device) {
    let lookup = MemoryLookup::new();
    let (a, b) = (Device::new(&lookup).await, Device::new(&lookup).await);
    let init = Command::Init {
        name: Some(name("device a")),
    };
    a.command(init).await;
    pair_manually(&a, &b, "device b").await;
    (a, b)
}
