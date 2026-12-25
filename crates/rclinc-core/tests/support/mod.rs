//! Engines wired together in memory, with simulated clipboards.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions
#![allow(dead_code)] // every test binary uses a different subset

use std::collections::{BTreeMap, VecDeque};

use rclinc_core::{
    Action, ClipText, Command, CommandError, DeviceId, DeviceKey, DeviceName, Engine, Event, Input,
    Message, PersistentState, Sensitivity, codec::HEADER_BYTES,
};

pub const MARKER: &str = "RCLINC_TEST_MARKER_";

/// One simulated device.
pub struct Node {
    pub engine: Engine,
    key: DeviceKey,
    /// What the engine last asked to be saved.
    saved: PersistentState,
    pub clipboard: Option<String>,
    /// Change reports the clipboard has not delivered yet.
    reports: VecDeque<String>,
    pub events: Vec<Event>,
    /// Every message this device ever sent.
    pub sent: Vec<Message>,
}

/// A step the simulated world could take next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Deliver { from: usize, to: usize },
    Report(usize),
}

#[derive(Default)]
pub struct World {
    pub nodes: Vec<Node>,
    /// Messages in flight per direction. Order within a direction is kept, as
    /// a stream does. Existing entries mark open connections.
    links: BTreeMap<(usize, usize), VecDeque<Message>>,
}

pub fn key(n: usize) -> DeviceKey {
    DeviceKey::from_bytes(&[u8::try_from(n).unwrap() + 1; 32])
}

pub fn name(n: usize) -> DeviceName {
    DeviceName::new(format!("device {n}")).unwrap()
}

impl World {
    /// Devices without a group.
    pub fn new(count: usize) -> Self {
        let mut world = Self::default();
        for n in 0..count {
            let saved = PersistentState::new(name(n));
            world.nodes.push(Node {
                engine: Engine::new(key(n), saved.clone()).unwrap(),
                key: key(n),
                saved,
                clipboard: None,
                reports: VecDeque::new(),
                events: Vec::new(),
                sent: Vec::new(),
            });
        }
        world
    }

    /// Devices that all joined one group and are connected and settled.
    pub fn group(count: usize) -> Self {
        let mut world = Self::new(count);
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
        self.nodes[n].reports.push_back(text.to_owned());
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
        self.input(a, Input::PeerConnected(self.id(b)));
        self.input(b, Input::PeerConnected(self.id(a)));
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
        node.engine = Engine::new(node.key.clone(), node.saved.clone()).unwrap();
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
        deliveries.chain(reports).collect()
    }

    /// Takes one of the possible steps. Returns whether there was any.
    pub fn step(&mut self, choice: usize) -> bool {
        let steps = self.steps();
        if steps.is_empty() {
            return false;
        }
        match steps[choice % steps.len()] {
            Step::Report(n) => {
                let text = self.nodes[n].reports.pop_front().unwrap();
                self.input(
                    n,
                    Input::ClipboardChanged {
                        text: ClipText::new(text),
                        sensitivity: Sensitivity::NotSensitive,
                    },
                );
            }
            Step::Deliver { from, to } => {
                let queue = self.links.get_mut(&(from, to)).unwrap();
                let message = queue.pop_front().unwrap();
                let bye = matches!(message, Message::Bye { .. });
                let from_id = self.id(from);
                self.input(
                    to,
                    Input::MessageReceived {
                        from: from_id,
                        message,
                    },
                );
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

    pub fn run(&mut self, n: usize, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::SaveState => {
                    self.nodes[n].saved = self.nodes[n].engine.persistent_state();
                }
                Action::WriteClipboard(text) => {
                    self.nodes[n].clipboard = Some(text.as_str().to_owned());
                    self.nodes[n].reports.push_back(text.as_str().to_owned());
                }
                Action::Send { to, message } => {
                    for peer in to {
                        self.transmit(n, peer, &message);
                    }
                }
                Action::Disconnect { peer, reason } => {
                    self.transmit(n, peer, &Message::Bye { reason });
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
        let to = self.index(to);
        if let Some(queue) = self.links.get_mut(&(from, to)) {
            queue.push_back(decoded);
        }
    }

    pub fn history(&self, n: usize) -> Vec<String> {
        let items = self.nodes[n].engine.history().items().iter();
        items.map(|item| item.text.as_str().to_owned()).collect()
    }

    /// How many messages of the kind `device` sent so far.
    pub fn sent_items(&self, n: usize) -> usize {
        let sent = self.nodes[n].sent.iter();
        sent.filter(|m| matches!(m, Message::ItemPush(_) | Message::HistoryItems(_)))
            .count()
    }
}
