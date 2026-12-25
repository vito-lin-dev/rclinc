//! The pairing protocol between real endpoints on loopback.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_core::{DeviceId, DeviceName, PairingCode, PairingError, PeerAddr};
use rclinc_net::{JoinError, MemoryLookup, NetConfig, NetEvent, Network, generate_key};
use tokio::{sync::mpsc, time::timeout};

const PATIENCE: Duration = Duration::from_secs(30);

struct Node {
    id: DeviceId,
    network: Network,
    events: mpsc::Receiver<NetEvent>,
}

impl Node {
    async fn start(lookup: &MemoryLookup) -> Self {
        let node = Self::start_with(lookup.clone()).await;
        lookup.set_endpoint_info(node.network.local_addr());
        node
    }

    /// Does not enter its address in `lookup`.
    async fn start_with(lookup: MemoryLookup) -> Self {
        let key = generate_key();
        let config = NetConfig::loopback(lookup);
        let (network, events) = Network::start(&key, &config).await.unwrap();
        Self {
            id: key.id(),
            network,
            events,
        }
    }

    async fn join(&self, code: &PairingCode, sponsor: DeviceId) -> Result<DeviceId, JoinError> {
        self.join_at(code, sponsor.into()).await
    }

    async fn join_at(&self, code: &PairingCode, sponsor: PeerAddr) -> Result<DeviceId, JoinError> {
        let name = DeviceName::new("newcomer").unwrap();
        let join = self
            .network
            .join_with_code(name, code.clone(), Some(sponsor));
        timeout(PATIENCE, join).await.unwrap()
    }

    async fn next_event(&mut self) -> NetEvent {
        timeout(PATIENCE, self.events.recv())
            .await
            .unwrap()
            .unwrap()
    }

    /// Waits for a device to prove itself, then answers it.
    async fn admit_next(&mut self, admitted: bool) -> (DeviceId, DeviceName) {
        match self.next_event().await {
            NetEvent::Paired { device, name } => {
                self.network.admit(device, admitted);
                (device, name)
            }
            other => panic!("{other:?}"),
        }
    }
}

async fn two_nodes() -> (Node, Node) {
    let lookup = MemoryLookup::new();
    (Node::start(&lookup).await, Node::start(&lookup).await)
}

/// A code that differs from `code`.
fn other_code(code: &PairingCode) -> PairingCode {
    let number = u32::from(code.clone());
    PairingCode::try_from(number ^ 1).unwrap()
}

#[tokio::test]
async fn the_right_code_works_exactly_once() {
    let (mut sponsor, newcomer) = two_nodes().await;
    let code = sponsor.network.open_pairing();
    let sponsor_id = sponsor.id;
    let (joined, (device, name)) =
        tokio::join!(newcomer.join(&code, sponsor_id), sponsor.admit_next(true));
    assert_eq!(joined, Ok(sponsor_id));
    assert_eq!(device, newcomer.id);
    assert_eq!(name.as_str(), "newcomer");

    assert!(!sponsor.network.is_pairing());
    let again = newcomer.join(&code, sponsor_id).await;
    assert_eq!(again, Err(JoinError::NotOpen));
}

#[tokio::test]
async fn invariant_s9_wrong_code_voids_the_right_one() {
    let (mut sponsor, newcomer) = two_nodes().await;
    let code = sponsor.network.open_pairing();
    let wrong = newcomer.join(&other_code(&code), sponsor.id).await;
    assert_eq!(wrong, Err(JoinError::Failed(PairingError::WrongCode)));
    assert_eq!(
        sponsor.next_event().await,
        NetEvent::PairingFailed(newcomer.id, PairingError::WrongCode)
    );
    let right = newcomer.join(&code, sponsor.id).await;
    assert_eq!(right, Err(JoinError::NotOpen));
}

#[tokio::test]
async fn invariant_s9_nothing_is_accepted_without_a_window() {
    let (mut sponsor, newcomer) = two_nodes().await;
    let code: PairingCode = "123456".parse().unwrap();
    let never_opened = newcomer.join(&code, sponsor.id).await;
    assert_eq!(never_opened, Err(JoinError::NotOpen));

    let code = sponsor.network.open_pairing();
    sponsor.network.close_pairing();
    let closed = newcomer.join(&code, sponsor.id).await;
    assert_eq!(closed, Err(JoinError::NotOpen));

    let old = sponsor.network.open_pairing();
    let new = sponsor.network.open_pairing();
    if old != new {
        let replaced = newcomer.join(&old, sponsor.id).await;
        assert_eq!(replaced, Err(JoinError::Failed(PairingError::WrongCode)));
    }
    // Refused attempts are not reported, only the one that used up a code.
    if old != new {
        assert_eq!(
            sponsor.next_event().await,
            NetEvent::PairingFailed(newcomer.id, PairingError::WrongCode)
        );
    }
    assert!(sponsor.events.try_recv().is_err());
}

#[tokio::test]
async fn a_newcomer_that_is_not_admitted_does_not_join() {
    let (mut sponsor, newcomer) = two_nodes().await;
    let code = sponsor.network.open_pairing();
    let sponsor_id = sponsor.id;
    let (joined, _) = tokio::join!(newcomer.join(&code, sponsor_id), sponsor.admit_next(false));
    assert_eq!(joined, Err(JoinError::Failed(PairingError::Refused)));
}

#[tokio::test]
async fn unknown_devices_and_missing_discovery_are_reported() {
    let (sponsor, newcomer) = two_nodes().await;
    let code = sponsor.network.open_pairing();
    let nobody = generate_key().id();
    let unknown = newcomer.join(&code, nobody).await;
    assert_eq!(unknown, Err(JoinError::Unreachable));
    let name = DeviceName::new("newcomer").unwrap();
    let search = newcomer.network.join_with_code(name, code, None);
    assert_eq!(search.await, Err(JoinError::NoDiscovery));
}

#[tokio::test]
async fn an_address_is_enough_to_find_a_device_and_does_not_replace_its_key() {
    let nowhere = MemoryLookup::new;
    let (mut sponsor, newcomer) =
        tokio::join!(Node::start_with(nowhere()), Node::start_with(nowhere()));
    let code = sponsor.network.open_pairing();
    let address = sponsor.network.addresses()[0];

    // Somebody else's address: the device behind it cannot prove to be that one.
    let other = PeerAddr {
        device: generate_key().id(),
        address: Some(address),
    };
    let wrong = newcomer.join_at(&code, other).await;
    assert_eq!(wrong, Err(JoinError::WrongDevice));

    let right = PeerAddr {
        device: sponsor.id,
        address: Some(address),
    };
    let (joined, _) = tokio::join!(newcomer.join_at(&code, right), sponsor.admit_next(true));
    assert_eq!(joined, Ok(sponsor.id));
}
