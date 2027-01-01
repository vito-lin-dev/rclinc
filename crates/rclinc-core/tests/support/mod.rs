//! Engines wired together in memory, with simulated clipboards.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions
#![allow(dead_code)] // every test binary uses a different subset

use std::collections::{BTreeMap, VecDeque};

use rclinc_core::{
    Action, ClipText, Command, CommandError, ContentHash, DeviceId, DeviceKey, DeviceName, Engine,
    Event, FetchError, Image, ImageData, Input, Message, PersistentState, Sensitivity,
    codec::HEADER_BYTES, v2,
};

pub const MARKER: &str = "RCLINC_TEST_MARKER_";

/// What a program can put into a simulated clipboard.
#[derive(Debug, Clone)]
pub enum Copied {
    Text(String),
    Picture(Image),
}

/// A request for an image that has not been answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fetch {
    pub id: u64,
    pub from: DeviceId,
    pub hash: ContentHash,
}

/// A message on its way, in the version of the connection.
#[derive(Debug, Clone)]
enum InFlight {
    First(Message),
    Second(v2::Message),
}

pub fn image(width: u32) -> Image {
    let bytes = [b"made up, width ".as_slice(), &width.to_be_bytes()].concat();
    Image::png(width, 1, ImageData::new(bytes))
}

/// One simulated device.
pub struct Node {
    pub engine: Engine,
    key: DeviceKey,
    /// What the engine last asked to be saved.
    saved: PersistentState,
    pub clipboard: Option<String>,
    /// Change reports the clipboard has not delivered yet.
    reports: VecDeque<Copied>,
    /// Whether the clipboard keeps to itself that we wrote an image, as most do.
    pub is_silent: bool,
    pub events: Vec<Event>,
    pub fetches: VecDeque<Fetch>,
    /// Every message of the first version this device ever sent.
    pub sent: Vec<Message>,
    /// The same for the second version.
    pub sent_v2: Vec<v2::Message>,
    /// Knows both versions and synchronises images.
    is_new: bool,
}

/// A step the simulated world could take next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Deliver { from: usize, to: usize },
    Report(usize),
    Fetch(usize),
}

#[derive(Default)]
pub struct World {
    pub nodes: Vec<Node>,
    /// Messages in flight per direction. Order within a direction is kept, as
    /// a stream does. Existing entries mark open connections.
    links: BTreeMap<(usize, usize), VecDeque<InFlight>>,
}

pub fn key(n: usize) -> DeviceKey {
    DeviceKey::from_bytes(&[u8::try_from(n).unwrap() + 1; 32])
}

pub fn name(n: usize) -> DeviceName {
    DeviceName::new(format!("device {n}")).unwrap()
}

impl World {
    /// Devices without a group, which only know the first version of the protocol.
    pub fn new(count: usize) -> Self {
        Self::with(&vec![false; count])
    }

    /// Devices without a group. Those marked `true` know both versions of the protocol and
    /// synchronise images.
    pub fn with(is_new: &[bool]) -> Self {
        let mut world = Self::default();
        for (n, &is_new) in is_new.iter().enumerate() {
            let saved = PersistentState::new(name(n));
            let mut engine = Engine::new(key(n), saved.clone()).unwrap();
            engine.set_images(is_new);
            world.nodes.push(Node {
                engine,
                key: key(n),
                saved,
                clipboard: None,
                reports: VecDeque::new(),
                is_silent: false,
                events: Vec::new(),
                fetches: VecDeque::new(),
                sent: Vec::new(),
                sent_v2: Vec::new(),
                is_new,
            });
        }
        world
    }

    /// Devices that all joined one group and are connected and settled.
    pub fn group(count: usize) -> Self {
        Self::group_with(&vec![false; count])
    }

    /// The same with devices as in [`World::with`].
    pub fn group_with(is_new: &[bool]) -> Self {
        let count = is_new.len();
        let mut world = Self::with(is_new);
        world.command(0, Command::Init { name: None }).unwrap();
        for n in 1..count {
            world.add_member(0, n);
            world.command(n, Command::Join(key(0).id().into())).unwrap();
            world.connect(0, n);
            world.settle();
        }
        world.connect_all();
        world.settle();
        world
    }

    pub fn id(&self, n: usize) -> DeviceId {
        self.nodes[n].engine.id()
    }

    fn index(&self, id: DeviceId) -> usize {
        self.nodes.iter().position(|n| n.engine.id() == id).unwrap()
    }

    pub fn command(&mut self, n: usize, command: Command) -> Result<(), CommandError> {
        let actions = self.nodes[n].engine.execute(command)?;
        self.run(n, actions);
        Ok(())
    }

    pub fn add_member(&mut self, by: usize, device: usize) {
        let command = Command::AddMember {
            device: key(device).id().into(),
            name: name(device),
        };
        self.command(by, command).unwrap();
    }

    /// The user copies a text. The report about it arrives later.
    pub fn copy(&mut self, n: usize, text: &str) {
        self.nodes[n].clipboard = Some(text.to_owned());
        self.nodes[n]
            .reports
            .push_back(Copied::Text(text.to_owned()));
    }

    /// The user copies an image.
    pub fn copy_image(&mut self, n: usize, width: u32) {
        self.copy_picture(n, image(width));
    }

    pub fn copy_picture(&mut self, n: usize, image: Image) {
        self.nodes[n].clipboard = Some(format!("image {}", image.info().width));
        self.nodes[n].reports.push_back(Copied::Picture(image));
    }

    pub fn input(&mut self, n: usize, input: Input) {
        let actions = self.nodes[n].engine.handle(input);
        self.run(n, actions);
    }

    /// Opens a connection unless there is one or a gate would refuse it.
    pub fn connect(&mut self, a: usize, b: usize) {
        let allowed = |x: usize, y: usize| {
            let peer = self.id(y);
            self.nodes[x].engine.allowed_peers().contains(&peer)
        };
        if a == b || self.links.contains_key(&(a, b)) || !allowed(a, b) || !allowed(b, a) {
            return;
        }
        self.links.insert((a, b), VecDeque::new());
        self.links.insert((b, a), VecDeque::new());
        for (here, there) in [(a, b), (b, a)] {
            let peer = self.id(there);
            let connected = if self.is_second(a, b) {
                Input::PeerConnectedV2(peer)
            } else {
                Input::PeerConnected(peer)
            };
            self.input(here, connected);
            let is_relayed = false;
            self.input(here, Input::PathChanged { peer, is_relayed });
        }
    }

    /// Whether these two talk in the second version of the protocol.
    pub fn is_second(&self, a: usize, b: usize) -> bool {
        self.nodes[a].is_new && self.nodes[b].is_new
    }

    pub fn connect_all(&mut self) {
        for a in 0..self.nodes.len() {
            for b in 0..a {
                self.connect(a, b);
            }
        }
    }

    /// Cuts a connection; messages in flight are lost.
    pub fn disconnect(&mut self, a: usize, b: usize) {
        if self.links.remove(&(a, b)).is_some() {
            self.links.remove(&(b, a));
            self.input(a, Input::PeerDisconnected(self.id(b)));
            self.input(b, Input::PeerDisconnected(self.id(a)));
        }
    }

    pub fn is_connected(&self, a: usize, b: usize) -> bool {
        self.links.contains_key(&(a, b))
    }

    /// Restarts a device from its saved state. The clipboard survives, but
    /// pending reports are lost, as the backend takes the present content as
    /// its baseline.
    pub fn restart(&mut self, n: usize) {
        for other in 0..self.nodes.len() {
            self.disconnect(n, other);
        }
        let node = &mut self.nodes[n];
        node.reports.clear();
        node.fetches.clear();
        node.engine = Engine::new(node.key.clone(), node.saved.clone()).unwrap();
        node.engine.set_images(node.is_new);
    }

    fn steps(&self) -> Vec<Step> {
        let deliveries = self
            .links
            .iter()
            .filter(|(_, queue)| !queue.is_empty())
            .map(|(&(from, to), _)| Step::Deliver { from, to });
        let reports = (0..self.nodes.len())
            .filter(|&n| !self.nodes[n].reports.is_empty())
            .map(Step::Report);
        let fetches = (0..self.nodes.len())
            .filter(|&n| !self.nodes[n].fetches.is_empty())
            .map(Step::Fetch);
        deliveries.chain(reports).chain(fetches).collect()
    }

    /// Takes one of the possible steps. Returns whether there was any.
    pub fn step(&mut self, choice: usize) -> bool {
        let steps = self.steps();
        if steps.is_empty() {
            return false;
        }
        match steps[choice % steps.len()] {
            Step::Report(n) => {
                let sensitivity = Sensitivity::NotSensitive;
                let input = match self.nodes[n].reports.pop_front().unwrap() {
                    Copied::Text(text) => Input::ClipboardChanged {
                        text: ClipText::new(text),
                        sensitivity,
                    },
                    Copied::Picture(image) => Input::ImageCopied { image, sensitivity },
                };
                self.input(n, input);
            }
            Step::Fetch(n) => {
                let fetch = self.nodes[n].fetches.pop_front().unwrap();
                let image = self.stored(self.index(fetch.from), fetch.hash);
                let result = image.ok_or(FetchError::NotThere);
                let id = fetch.id;
                self.input(n, Input::ImageFetched { id, result });
            }
            Step::Deliver { from, to } => {
                let queue = self.links.get_mut(&(from, to)).unwrap();
                let message = queue.pop_front().unwrap();
                let bye = matches!(
                    message,
                    InFlight::First(Message::Bye { .. })
                        | InFlight::Second(v2::Message::Bye { .. })
                );
                let from_id = self.id(from);
                let input = match message {
                    InFlight::First(message) => Input::MessageReceived {
                        from: from_id,
                        message,
                    },
                    InFlight::Second(message) => Input::MessageReceivedV2 {
                        from: from_id,
                        message,
                    },
                };
                self.input(to, input);
                if bye {
                    self.disconnect(from, to);
                }
            }
        }
        true
    }

    /// Runs until nothing is left to do.
    pub fn settle(&mut self) {
        for choice in 0..20_000 {
            if !self.step(choice) {
                return;
            }
        }
        panic!("the devices keep talking forever");
    }

    /// The image, if the device has it.
    pub fn stored(&self, n: usize, hash: ContentHash) -> Option<Image> {
        let mut images = self.nodes[n].engine.stored_images();
        images.find(|image| image.hash() == hash).cloned()
    }

    pub fn run(&mut self, n: usize, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::SaveState => {
                    self.nodes[n].saved = self.nodes[n].engine.persistent_state();
                }
                Action::WriteClipboard(text) => {
                    self.nodes[n].clipboard = Some(text.as_str().to_owned());
                    let report = Copied::Text(text.as_str().to_owned());
                    self.nodes[n].reports.push_back(report);
                }
                Action::WriteImage(image) => {
                    let width = image.info().width;
                    self.nodes[n].clipboard = Some(format!("image {width}"));
                    if !self.nodes[n].is_silent {
                        self.nodes[n].reports.push_back(Copied::Picture(image));
                    }
                }
                Action::FetchImage { id, from, hash, .. } => {
                    self.nodes[n].fetches.push_back(Fetch { id, from, hash });
                }
                Action::CancelFetch { id } => {
                    self.nodes[n].fetches.retain(|fetch| fetch.id != id);
                }
                Action::Send { to, message } => {
                    for peer in to {
                        self.transmit(n, peer, &message);
                    }
                }
                Action::SendV2 { to, message } => {
                    for peer in to {
                        self.transmit_v2(n, peer, &message);
                    }
                }
                Action::Disconnect { peer, reason } => {
                    if self.is_second(n, self.index(peer)) {
                        self.transmit_v2(n, peer, &v2::Message::Bye { reason });
                    } else {
                        self.transmit(n, peer, &Message::Bye { reason });
                    }
                }
                Action::Event(event) => self.nodes[n].events.push(event),
            }
        }
    }

    /// Sends through the real encoding, so that limits apply here too.
    fn transmit(&mut self, from: usize, to: DeviceId, message: &Message) {
        let frame = message.to_frame().unwrap();
        let decoded = Message::from_payload(&frame[HEADER_BYTES..]).unwrap();
        self.nodes[from].sent.push(decoded.clone());
        self.queue(from, to, InFlight::First(decoded));
    }

    fn transmit_v2(&mut self, from: usize, to: DeviceId, message: &v2::Message) {
        let frame = message.to_frame().unwrap();
        let decoded = v2::Message::from_payload(&frame[HEADER_BYTES..]).unwrap();
        self.nodes[from].sent_v2.push(decoded.clone());
        self.queue(from, to, InFlight::Second(decoded));
    }

    fn queue(&mut self, from: usize, to: DeviceId, message: InFlight) {
        let to = self.index(to);
        let second = matches!(message, InFlight::Second(_));
        assert_eq!(second, self.is_second(from, to), "the wrong version");
        if let Some(queue) = self.links.get_mut(&(from, to)) {
            queue.push_back(message);
        }
    }

    pub fn history(&self, n: usize) -> Vec<String> {
        let items = self.nodes[n].engine.history().items().iter();
        items
            .map(|item| match &item.content {
                v2::Content::Text(text) => text.as_str().to_owned(),
                v2::Content::Image(image) => format!("image {}", image.width),
            })
            .collect()
    }

    /// How many messages of the kind `device` sent so far.
    pub fn sent_items(&self, n: usize) -> usize {
        let sent = self.nodes[n].sent.iter();
        sent.filter(|m| matches!(m, Message::ItemPush(_) | Message::HistoryItems(_)))
            .count()
    }
}
