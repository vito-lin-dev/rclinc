//! Engines driven by real endpoints. Also used by the unit tests of the crate.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions
#![allow(dead_code)] // every user needs a different subset

use std::{collections::BTreeMap, time::Duration};

use rclinc_core::{
    Action, Command, ContentHash, DeviceKey, DeviceName, Engine, Event, FetchError, GroupStatus,
    Image, ImageData, Input, PersistentState,
};
use rclinc_net::{Events, MemoryLookup, NetConfig, NetEvent, Network, PathKind, Peers, Progress};
use tokio::{
    task::{AbortHandle, JoinSet},
    time::timeout,
};

pub const PATIENCE: Duration = Duration::from_secs(20);

pub fn key(n: u8) -> DeviceKey {
    DeviceKey::from_bytes(&[n; 32])
}

pub fn name(n: u8) -> DeviceName {
    DeviceName::new(format!("device {n}")).unwrap()
}

/// An engine driven by a real endpoint.
pub struct Node {
    pub engine: Engine,
    pub network: Network,
    pub events: Events,
    pub log: Vec<Event>,
    pub clipboard: Vec<String>,
    /// What it sends to those who ask for images, instead of what it has.
    pub forged: Option<BTreeMap<ContentHash, ImageData>>,
    fetches: JoinSet<(u64, Result<Image, FetchError>)>,
    fetching: BTreeMap<u64, AbortHandle>,
}

impl Node {
    pub async fn start(n: u8, lookup: &MemoryLookup) -> Self {
        let config = NetConfig::loopback(lookup.clone());
        let (network, events) = Network::start(&key(n), &config).await.unwrap();
        lookup.set_endpoint_info(network.local_addr());
        Self::with_network(n, network, events)
    }

    pub fn with_network(n: u8, network: Network, events: Events) -> Self {
        Self {
            engine: Engine::new(key(n), PersistentState::new(name(n))).unwrap(),
            network,
            events,
            log: Vec::new(),
            clipboard: Vec::new(),
            forged: None,
            fetches: JoinSet::new(),
            fetching: BTreeMap::new(),
        }
    }

    pub fn command(&mut self, command: Command) {
        let actions = self.engine.execute(command).unwrap();
        self.run(actions);
    }

    pub fn run(&mut self, actions: Vec<Action>) {
        self.network.set_peers(&Peers {
            devices: self.engine.peer_addrs(),
            accept_incoming: self.engine.status() == GroupStatus::Member,
        });
        for action in actions {
            match action {
                Action::SaveState => {}
                Action::WriteClipboard(text) => self.clipboard.push(text.as_str().to_owned()),
                Action::Send { to, message } => {
                    for peer in to {
                        self.network.send(peer, message.clone());
                    }
                }
                Action::WriteImage(image) => {
                    let info = image.info();
                    let words = format!("image {}x{}", info.width, info.height);
                    self.clipboard.push(words);
                }
                Action::FetchImage {
                    id,
                    from,
                    hash,
                    info,
                } => {
                    let fetch =
                        self.network
                            .fetch_image(from, hash, info.bytes, &Progress::default());
                    let work = async move {
                        let data = fetch.await?;
                        // The sizes are not looked at here.
                        Ok(Image::png(info.width, info.height, data))
                    };
                    let task = self.fetches.spawn(async move { (id, work.await) });
                    self.fetching.insert(id, task);
                }
                Action::CancelFetch { id } => {
                    if let Some(task) = self.fetching.remove(&id) {
                        task.abort();
                    }
                }
                Action::SendV2 { to, message } => {
                    for peer in to {
                        self.network.send_v2(peer, message.clone());
                    }
                }
                Action::Disconnect { peer, reason } => self.network.disconnect(peer, reason),
                Action::Event(event) => self.log.push(event),
            }
        }
        let images = self.engine.stored_images();
        let images = images.map(|image| (image.hash(), image.data().clone()));
        let images = self.forged.clone().unwrap_or_else(|| images.collect());
        self.network.offer_images(images);
    }

    pub async fn next(&mut self) {
        let event = tokio::select! {
            event = self.events.recv() => event.unwrap(),
            (id, result) = fetched(&mut self.fetches) => {
                let actions = self.engine.handle(Input::ImageFetched { id, result });
                return self.run(actions);
            }
        };
        let input = match event {
            NetEvent::Connected(peer) if self.network.is_second_version(peer) => {
                Input::PeerConnectedV2(peer)
            }
            NetEvent::Connected(peer) => Input::PeerConnected(peer),
            NetEvent::Disconnected(peer) => Input::PeerDisconnected(peer),
            NetEvent::PathChanged(peer, kind) => Input::PathChanged {
                peer,
                is_relayed: kind == PathKind::Relay,
            },
            NetEvent::Message(from, message) => Input::MessageReceived { from, message },
            NetEvent::MessageV2(from, message) => Input::MessageReceivedV2 { from, message },
            NetEvent::NonMemberRejected(device) => {
                self.log.push(Event::NonMemberRejected { device });
                return;
            }
            NetEvent::ProtocolViolation(peer, problem) => {
                self.log.push(Event::ProtocolViolation { peer, problem });
                return;
            }
            other => panic!("{other:?}"),
        };
        let actions = self.engine.handle(input);
        self.run(actions);
    }
}

/// Waits for the next fetch that ends without having been cancelled.
async fn fetched(
    fetches: &mut JoinSet<(u64, Result<Image, FetchError>)>,
) -> (u64, Result<Image, FetchError>) {
    while let Some(fetch) = fetches.join_next().await {
        if let Ok(fetch) = fetch {
            return fetch;
        }
    }
    std::future::pending().await
}

/// Runs both nodes until `done`, failing the test if that takes too long.
pub async fn drive(a: &mut Node, b: &mut Node, done: impl Fn(&Node, &Node) -> bool) {
    let work = async {
        while !done(a, b) {
            tokio::select! {
                () = a.next() => {}
                () = b.next() => {}
            }
        }
    };
    timeout(PATIENCE, work).await.unwrap();
}

pub fn synced(a: &Node, b: &Node) -> bool {
    a.engine.is_synced_with(&b.engine.id()) && b.engine.is_synced_with(&a.engine.id())
}

/// Lets `b` join a group founded by `a` and waits until both are settled.
pub async fn join(a: &mut Node, b: &mut Node) {
    a.command(Command::Init { name: None });
    a.command(Command::AddMember {
        device: b.engine.id().into(),
        name: name(2),
    });
    b.command(Command::Join(a.engine.id().into()));
    drive(a, b, synced).await;
}
