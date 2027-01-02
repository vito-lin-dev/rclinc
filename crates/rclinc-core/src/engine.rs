//! The sync engine: a state machine without any I/O.
//!
//! Inputs go in, actions come out. The caller executes the actions in order
//! and must finish [`Action::SaveState`] before sending anything after it, so
//! that a timestamp is never reused after a crash.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    net::SocketAddr,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    ByeReason, ClipText, ContentHash, DeviceId, DeviceKey, DeviceName, Direction, Event,
    HashPrefix, History, Image, ImageInfo, ItemError, LamportClock, LamportTs, Membership,
    MembershipChange, MembershipDigest, MembershipError, Pause, PeerAddr, Record, Refusal,
    Sensitivity, VersionGap, check_local_text,
    images::{FetchError, ImageState, MAX_RELAYED_BYTES, Request, Store, Wanted},
    v2::{AppVersion, Capabilities, Content, DeviceKind, Hello, Item, Message},
};

/// How many of our own clipboard writes may await their change report.
const MAX_PENDING_WRITES: usize = 16;

/// Everything the engine needs to survive a restart. Contains no clipboard
/// content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistentState {
    /// Name of this device.
    pub name: DeviceName,
    /// Lamport counter.
    pub counter: u64,
    /// Clear mark.
    pub cleared_up_to: Option<LamportTs>,
    /// Membership records.
    pub records: Vec<Record>,
    /// The member a join in progress goes through.
    pub joining: Option<DeviceId>,
    /// Where the user says other members are. Never sent to anyone.
    pub addresses: BTreeMap<DeviceId, SocketAddr>,
    /// Set while the user has paused synchronisation, so that a restart does not
    /// quietly resume it.
    pub pause: Option<Pause>,
}

impl PersistentState {
    /// State of a device that has not joined any group.
    pub fn new(name: DeviceName) -> Self {
        Self {
            name,
            counter: 0,
            cleared_up_to: None,
            records: Vec::new(),
            joining: None,
            addresses: BTreeMap::new(),
            pause: None,
        }
    }
}

/// Something that happened outside the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The local clipboard has new text.
    ClipboardChanged {
        /// The text. Backends may leave it empty if it is sensitive.
        text: ClipText,
        /// What the backend knows about its sensitivity.
        sensitivity: Sensitivity,
    },
    /// The local clipboard has a new image. Backends do not read those that are sensitive.
    ImageCopied {
        /// The image.
        image: Image,
        /// What the backend knows about its sensitivity.
        sensitivity: Sensitivity,
    },
    /// The local clipboard has a new image that exceeds the limits. Backends do not read those.
    LargeImageCopied {
        /// What the backend knows about its sensitivity.
        sensitivity: Sensitivity,
    },
    /// The image that [`Action::WriteImage`] asked for is in the clipboard. Whatever is reported
    /// after this was copied after that.
    ImageWritten(ContentHash),
    /// A connection to a device is ready for messages of the first version.
    PeerConnected(DeviceId),
    /// A connection to a device is ready for messages of the second version.
    PeerConnectedV2(DeviceId),
    /// The connection to a device is gone.
    PeerDisconnected(DeviceId),
    /// A message arrived over a connection of the first version.
    MessageReceived {
        /// The device at the other end of the connection.
        from: DeviceId,
        /// The message.
        message: crate::Message,
    },
    /// A message arrived over a connection of the second version.
    MessageReceivedV2 {
        /// The device at the other end of the connection.
        from: DeviceId,
        /// The message.
        message: Message,
    },
    /// Whether new images wait until the user asks for them, for instance because the traffic
    /// costs money. Until this comes for the first time, they do not.
    SavesData(bool),
    /// An answer to [`Action::FetchImage`]. Whoever gives it has checked that the image is what
    /// the item describes.
    ImageFetched {
        /// The number of the request.
        id: u64,
        /// The image, or why it did not come.
        result: Result<Image, FetchError>,
    },
    /// Data to and from a connected device now travels like this. Until this is known, it is
    /// taken to go through a relay.
    PathChanged {
        /// The device.
        peer: DeviceId,
        /// Whether it goes through a relay.
        is_relayed: bool,
    },
    /// The present time in milliseconds since 1970. Only a pause depends on it.
    TimeIs(u64),
}

/// Something the user asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Found a new group with this device as its first member.
    Init {
        /// New name for this device, if it should change.
        name: Option<DeviceName>,
    },
    /// Join the group of a member that already added this device.
    Join(PeerAddr),
    /// Add a device to the group.
    AddMember {
        /// The new device.
        device: PeerAddr,
        /// Its name.
        name: DeviceName,
    },
    /// Remember where a member is, or forget it.
    SetAddress {
        /// The member.
        device: DeviceId,
        /// Its address.
        address: Option<SocketAddr>,
    },
    /// Revoke a member.
    Revoke {
        /// The member to revoke.
        device: DeviceId,
        /// Also revoke everything it introduced.
        cascade: bool,
    },
    /// Clear the history on all devices.
    ClearHistory,
    /// Treat a text as copied on this device.
    Push(ClipText),
    /// Put a text from the history into the clipboard again.
    Copy(Selection),
    /// Let no texts through, in neither direction.
    Pause(Pause),
    /// End the pause. The caller must have passed on all earlier changes of the
    /// clipboard before.
    Resume,
}

/// Names an entry of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    /// Its position; 1 is the newest entry.
    Number(usize),
    /// The beginning of its hash.
    Hash(HashPrefix),
}

/// Why a command was not carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CommandError {
    /// The device has no group yet.
    #[error("this device does not belong to a group yet; run `rclinc init` or join one")]
    NotInitialized,
    /// The device already has a group.
    #[error("this device already belongs to a group")]
    AlreadyInitialized,
    /// This device has been revoked.
    #[error("this device has been revoked; it needs a new identity to join again")]
    Revoked,
    /// The device is already a member.
    #[error("that device is already a member")]
    AlreadyMember,
    /// The device has been revoked and can never return.
    #[error("that device has been revoked; it needs a new identity to join again")]
    DeviceRevoked,
    /// The device is not a member.
    #[error("that device is not a member")]
    NotMember,
    /// The command makes no sense for the local device.
    #[error("that is the id of this device")]
    SameDevice,
    /// The text cannot be synchronised.
    #[error("the text is empty or larger than 1 MiB")]
    UnsuitableText,
    /// The history has fewer entries.
    #[error("the history has only {0} entries")]
    NoSuchNumber(usize),
    /// The entry is an image that is neither here nor on a connected device.
    #[error("no connected device has that image any more")]
    NoImage,
    /// No hash starts like that.
    #[error("no entry of the history has a hash that starts like this")]
    NoSuchHash,
    /// Several hashes start like that.
    #[error("several entries have a hash that starts like this; give more digits")]
    AmbiguousHash,
    /// Texts from this device stay here for now.
    #[error("synchronisation is paused; continue with `rclinc resume`")]
    Paused,
    /// Texts from this device stay here.
    #[error("this device only receives, because of sync.direction in config.toml")]
    ReceiveOnly,
    /// The records could not be extended.
    #[error(transparent)]
    Membership(#[from] MembershipError),
    /// The logical clock cannot advance any more.
    #[error(transparent)]
    ClockExhausted(#[from] crate::ClockExhausted),
}

/// Something the caller has to do for the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Store [`Engine::persistent_state`] before executing later actions.
    SaveState,
    /// Put a text into the local clipboard.
    WriteClipboard(ClipText),
    /// Put an image into the local clipboard.
    WriteImage(Image),
    /// Get an image from a connected device and answer with [`Input::ImageFetched`], unless it is
    /// cancelled before.
    FetchImage {
        /// Number of the request.
        id: u64,
        /// The device to ask.
        from: DeviceId,
        /// What to ask for.
        hash: ContentHash,
        /// What it has to be.
        info: ImageInfo,
    },
    /// Stop getting an image and forget what has arrived of it.
    CancelFetch {
        /// Number of the request.
        id: u64,
    },
    /// Send a message to one or more devices with a connection of the first version.
    Send {
        /// The receivers.
        to: Vec<DeviceId>,
        /// The message.
        message: crate::Message,
    },
    /// Send a message to one or more devices with a connection of the second version.
    SendV2 {
        /// The receivers.
        to: Vec<DeviceId>,
        /// The message.
        message: Message,
    },
    /// Say goodbye, then close the connection to a device.
    Disconnect {
        /// The device.
        peer: DeviceId,
        /// The reason to give.
        reason: ByeReason,
    },
    /// Record an event.
    Event(Event),
}

/// Relation of this device to a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupStatus {
    /// No group yet; `joining` names the member we try to join through.
    Uninitialized {
        /// The member to contact, if a join is under way.
        joining: Option<DeviceId>,
    },
    /// Member of a group.
    Member,
    /// Revoked. Nothing is synchronised any more.
    Revoked,
}

/// Counts of local clipboard changes that needed special treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counters {
    /// Dropped because they were marked as sensitive.
    pub sensitive: u64,
    /// Dropped because they were too large.
    pub too_large: u64,
    /// Dropped because the logical clock cannot advance any more.
    pub clock_exhausted: u64,
    /// Synchronised although the backend cannot recognise sensitive content.
    pub unknown_sensitivity: u64,
    /// Not looked at because of a pause or the direction.
    pub ignored: u64,
}

/// Progress of the conversation with one connected device.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// Our `Hello` is out, theirs is missing.
    AwaitHello,
    /// Membership differs; their records are missing. Remembers what their
    /// `Hello` said for when they arrive.
    AwaitRecords {
        known: Vec<LamportTs>,
        cleared_up_to: Option<LamportTs>,
    },
    /// Membership is settled; history flows freely.
    Active,
}

/// The version of the protocol that a connection uses from its beginning to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    First,
    Second,
}

impl Wire {
    fn number(self) -> u16 {
        match self {
            Self::First => crate::PROTOCOL_VERSION,
            Self::Second => crate::v2::PROTOCOL_VERSION,
        }
    }
}

/// What a connected device has said about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The version of the protocol it is connected with. The first one says nothing else.
    pub protocol: u16,
    /// What it can do.
    pub capabilities: Capabilities,
    /// What sort of device it is.
    pub kind: DeviceKind,
    /// The version of its program.
    pub app: AppVersion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Peer {
    wire: Wire,
    /// Known once its `Hello` has arrived.
    about: Option<About>,
    is_relayed: bool,
    /// Items it has announced, or that were sent to it.
    knows: BTreeSet<LamportTs>,
    phase: Phase,
    /// Digest of the record set the peer will have after processing what we
    /// sent, as far as we know.
    announced_membership: MembershipDigest,
    /// The clear mark the peer has learnt from us.
    announced_clear: Option<LamportTs>,
    /// Items went missing here after we told the peer what we have.
    announced_too_much: bool,
}

impl Peer {
    /// Whether it wants to hear about images. Only the second version can say so.
    fn receives_images(&self) -> bool {
        let about = self.about.as_ref();
        about.is_some_and(|about| about.capabilities.contains(Capabilities::RECEIVES_IMAGES))
    }

    fn receives(&self, item: &Item) -> bool {
        match item.content {
            Content::Text(_) => true,
            Content::Image(_) => self.receives_images(),
        }
    }
}

/// The state machine.
#[derive(Debug)]
pub struct Engine {
    key: DeviceKey,
    id: DeviceId,
    name: DeviceName,
    clock: LamportClock,
    history: History<Item>,
    membership: Membership,
    joining: Option<DeviceId>,
    /// Only for devices in [`Engine::allowed_peers`].
    addresses: BTreeMap<DeviceId, SocketAddr>,
    peers: BTreeMap<DeviceId, Peer>,
    /// Hashes of what was written to the clipboard and whose change report is still
    /// to come, oldest first.
    pending_writes: VecDeque<ContentHash>,
    /// The image that was written to the clipboard and has been there ever since. Systems may
    /// report it more than once, for instance when they convert it to other formats.
    written_image: Option<ContentHash>,
    counters: Counters,
    /// The newest timestamp that was ever at the top of the history. Items that
    /// reach the top because something newer went away are not written to the
    /// clipboard: that would surprise the user with an older text.
    newest_top: Option<LamportTs>,
    direction: Direction,
    pause: Option<Pause>,
    /// Whether images are synchronised here.
    images: bool,
    /// Whether only those images are fetched that the user asks for.
    saves_data: bool,
    store: Store,
    /// The images to be fetched: at most one that was chosen, and one that was the newest item.
    wanted: Vec<Wanted>,
    /// Number of the last request for an image.
    last_request: u64,
    kind: DeviceKind,
    app: AppVersion,
    state_changed: bool,
}

impl Engine {
    /// Restores an engine. The history starts empty and is fetched from the
    /// other members once they connect.
    pub fn new(key: DeviceKey, state: PersistentState) -> Result<Self, MembershipError> {
        let id = key.id();
        let membership = if state.records.is_empty() {
            Membership::default()
        } else {
            let membership = Membership::adopt(state.records, &[])?;
            if !membership.has_joined(&id) {
                return Err(MembershipError::NotIncluded);
            }
            membership
        };
        let mut engine = Self {
            key,
            id,
            name: state.name,
            clock: LamportClock::new(state.counter),
            history: History::new(state.cleared_up_to),
            membership,
            joining: state.joining,
            addresses: state.addresses,
            peers: BTreeMap::new(),
            pending_writes: VecDeque::new(),
            written_image: None,
            counters: Counters::default(),
            newest_top: None,
            direction: Direction::default(),
            pause: state.pause,
            images: false,
            saves_data: false,
            store: Store::default(),
            wanted: Vec::new(),
            last_request: 0,
            kind: DeviceKind::default(),
            app: AppVersion::default(),
            state_changed: false,
        };
        engine.observe_records();
        Ok(engine)
    }

    /// The part of the state that has to be stored.
    pub fn persistent_state(&self) -> PersistentState {
        PersistentState {
            name: self.name.clone(),
            counter: self.clock.counter(),
            cleared_up_to: self.history.cleared_up_to(),
            records: self.membership.records().cloned().collect(),
            joining: self.joining,
            addresses: self.addresses.clone(),
            pause: self.pause,
        }
    }

    /// Changes which way texts travel. This is a setting and not part of the state.
    pub fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
    }

    /// Which way texts travel while there is no pause.
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Turns the synchronisation of images on or off, which it is until then. A setting like the
    /// direction. Devices that are connected already only hear of it with the next connection.
    pub fn set_images(&mut self, images: bool) {
        self.images = images;
    }

    /// Sets what other devices are told about this one.
    pub fn introduce(&mut self, kind: DeviceKind, app: AppVersion) {
        self.kind = kind;
        self.app = app;
    }

    /// The images on this device that belong to an item, for devices that ask for them.
    pub fn stored_images(&self) -> impl Iterator<Item = &Image> {
        self.store.iter()
    }

    /// Whether images are synchronised here.
    pub fn syncs_images(&self) -> bool {
        self.images
    }

    /// Where an image of the history is.
    pub fn image_state(&self, hash: ContentHash) -> ImageState {
        let is_fetched = |wanted: &Wanted| wanted.hash == hash && wanted.request.is_some();
        if self.store.get(hash).is_some() {
            ImageState::Here
        } else if self.wanted.iter().any(is_fetched) {
            ImageState::Fetching
        } else if self.sources(hash).is_empty() {
            ImageState::Unavailable
        } else {
            ImageState::Available
        }
    }

    /// An image of the history, if it is on this device.
    pub fn stored_image(&self, hash: ContentHash) -> Option<&Image> {
        self.store.get(hash)
    }

    /// What a connected device has said about itself, once it has.
    pub fn about(&self, peer: &DeviceId) -> Option<&About> {
        self.peers.get(peer)?.about.as_ref()
    }

    /// The pause in progress.
    pub fn pause(&self) -> Option<Pause> {
        self.pause
    }

    /// Id of this device.
    pub fn id(&self) -> DeviceId {
        self.id
    }

    /// Name of this device.
    pub fn name(&self) -> &DeviceName {
        &self.name
    }

    /// Changes the name of this device, which the other members only learn from the one
    /// that lets it in. So this belongs right before [`Command::Join`], which also saves it,
    /// and does nothing once the device is in a group.
    pub fn set_name(&mut self, name: DeviceName) {
        if matches!(self.status(), GroupStatus::Uninitialized { .. }) {
            self.name = name;
        }
    }

    /// The shared history.
    pub fn history(&self) -> &History<Item> {
        &self.history
    }

    /// The membership records and what they mean.
    pub fn membership(&self) -> &Membership {
        &self.membership
    }

    /// Counts of dropped and unclassifiable clipboard changes.
    pub fn counters(&self) -> Counters {
        self.counters
    }

    /// Relation of this device to a group.
    pub fn status(&self) -> GroupStatus {
        if self.membership.is_member(&self.id) {
            GroupStatus::Member
        } else if self.membership.is_revoked(&self.id) {
            GroupStatus::Revoked
        } else {
            GroupStatus::Uninitialized {
                joining: self.joining,
            }
        }
    }

    /// Whether `peer` finished the opening exchange and is synchronised.
    pub fn is_synced_with(&self, peer: &DeviceId) -> bool {
        self.peers
            .get(peer)
            .is_some_and(|peer| peer.phase == Phase::Active)
    }

    /// The devices this device may exchange messages with: the other members,
    /// or the one member a join goes through. Everyone else must be refused
    /// before any message is exchanged.
    pub fn allowed_peers(&self) -> Vec<DeviceId> {
        match self.status() {
            GroupStatus::Member => {
                let members = self.membership.members().map(|(device, _)| *device);
                members.filter(|device| *device != self.id).collect()
            }
            GroupStatus::Uninitialized { joining } => joining.into_iter().collect(),
            GroupStatus::Revoked => Vec::new(),
        }
    }

    /// Where the user says `device` is.
    pub fn address_of(&self, device: &DeviceId) -> Option<SocketAddr> {
        self.addresses.get(device).copied()
    }

    /// [`Engine::allowed_peers`] together with their addresses.
    pub fn peer_addrs(&self) -> Vec<PeerAddr> {
        let peers = self.allowed_peers().into_iter();
        let locate = |device| PeerAddr {
            device,
            address: self.address_of(&device),
        };
        peers.map(locate).collect()
    }

    /// Processes an input and returns what has to be done about it.
    pub fn handle(&mut self, input: Input) -> Vec<Action> {
        let mut out = Vec::new();
        match input {
            Input::ClipboardChanged { text, sensitivity } => {
                self.on_clipboard_changed(text, sensitivity, &mut out);
            }
            Input::ImageCopied { image, sensitivity } => {
                self.on_image_copied(Some(&image), sensitivity, &mut out);
            }
            Input::LargeImageCopied { sensitivity } => {
                self.on_image_copied(None, sensitivity, &mut out);
            }
            Input::ImageWritten(hash) => self.on_image_written(hash),
            Input::PeerConnected(peer) => self.on_connected(peer, Wire::First, &mut out),
            Input::PeerConnectedV2(peer) => self.on_connected(peer, Wire::Second, &mut out),
            Input::PeerDisconnected(peer) => {
                self.peers.remove(&peer);
            }
            Input::MessageReceived { from, message } => {
                self.on_message(from, Wire::First, message.into(), &mut out);
            }
            Input::MessageReceivedV2 { from, message } => {
                self.on_message(from, Wire::Second, message, &mut out);
            }
            // What is under way goes on. Ending it would waste what has arrived already.
            Input::SavesData(saves_data) => self.saves_data = saves_data,
            Input::ImageFetched { id, result } => self.on_image_fetched(id, result, &mut out),
            Input::PathChanged { peer, is_relayed } => {
                if let Some(peer) = self.peers.get_mut(&peer) {
                    peer.is_relayed = is_relayed;
                }
            }
            Input::TimeIs(now) => {
                let until = self.pause.and_then(|pause| pause.until);
                if until.is_some_and(|until| until <= now) {
                    self.set_pause(None);
                }
            }
        }
        self.finish(out)
    }

    /// Carries out a command and returns what has to be done about it.
    pub fn execute(&mut self, command: Command) -> Result<Vec<Action>, CommandError> {
        let mut out = Vec::new();
        match command {
            Command::Init { name } => {
                self.require_uninitialized()?;
                if let Some(name) = name {
                    self.name = name;
                }
                let ts = self.tick()?;
                let genesis = Record::genesis(&self.key, self.name.clone(), ts);
                self.joining = None;
                self.addresses.clear();
                self.add_records([genesis], &mut out)?;
            }
            Command::Join(PeerAddr {
                device: peer,
                address,
            }) => {
                self.require_uninitialized()?;
                if peer == self.id {
                    return Err(CommandError::SameDevice);
                }
                self.joining = Some(peer);
                self.addresses = address.map(|address| (peer, address)).into_iter().collect();
                self.state_changed = true;
                // Forget about a previous attempt through someone else.
                let others: Vec<_> = self.peers.keys().copied().collect();
                for other in others.into_iter().filter(|other| *other != peer) {
                    self.disconnect(other, ByeReason::Shutdown, &mut out);
                }
            }
            Command::AddMember {
                device: PeerAddr { device, address },
                name,
            } => {
                self.require_member()?;
                if self.membership.is_revoked(&device) {
                    return Err(CommandError::DeviceRevoked);
                }
                if self.membership.is_member(&device) {
                    return Err(CommandError::AlreadyMember);
                }
                let ts = self.tick()?;
                let record = Record::join(&self.key, device, name, ts);
                self.add_records([record], &mut out)?;
                if let Some(address) = address {
                    self.addresses.insert(device, address);
                }
            }
            Command::SetAddress { device, address } => {
                if device == self.id {
                    return Err(CommandError::SameDevice);
                }
                if !self.allowed_peers().contains(&device) {
                    return Err(CommandError::NotMember);
                }
                match address {
                    Some(address) => self.addresses.insert(device, address),
                    None => self.addresses.remove(&device),
                };
                self.state_changed = true;
            }
            Command::Revoke { device, cascade } => {
                self.require_member()?;
                self.revoke(device, cascade, &mut out)?;
            }
            Command::ClearHistory => {
                self.require_member()?;
                let up_to = self.tick()?;
                self.raise_clear_mark(up_to, None, &mut out);
            }
            Command::Push(text) => {
                self.require_member()?;
                self.require_sending()?;
                check_local_text(&text, Sensitivity::NotSensitive)
                    .map_err(|_| CommandError::UnsuitableText)?;
                self.add_local_text(text, &mut out)?;
            }
            Command::Copy(selection) => {
                self.require_member()?;
                let item = self.find(&selection)?;
                match item.content.clone() {
                    Content::Text(text) => {
                        if self.require_sending().is_ok() {
                            // Does nothing if it is at the top already.
                            self.add_local_text(text.clone(), &mut out)?;
                        }
                        self.write_clipboard(text, &mut out);
                    }
                    Content::Image(info) => {
                        let hash = item.hash;
                        if let Some(image) = self.store.get(hash).cloned() {
                            self.copy_image(image, &mut out)?;
                        } else {
                            self.choose_image(hash, info, &mut out)?;
                        }
                    }
                }
            }
            Command::Pause(pause) => self.set_pause(Some(pause)),
            Command::Resume => self.set_pause(None),
        }
        Ok(self.finish(out))
    }

    /// Puts the save action first, before anything that relies on it.
    fn finish(&mut self, mut out: Vec<Action>) -> Vec<Action> {
        self.look_after_images(&mut out);
        if std::mem::take(&mut self.state_changed) {
            out.insert(0, Action::SaveState);
        }
        out
    }

    fn tick(&mut self) -> Result<LamportTs, crate::ClockExhausted> {
        let ts = self.clock.tick(self.id)?;
        self.state_changed = true;
        Ok(ts)
    }

    fn observe(&mut self, counter: u64) {
        let before = self.clock.counter();
        self.clock.observe(counter);
        self.state_changed |= self.clock.counter() != before;
    }

    /// Catches up with the timestamps of the membership records.
    fn observe_records(&mut self) {
        let counters = self
            .membership
            .records()
            .map(|r| r.statement().ts().counter);
        let newest = counters.max().unwrap_or_default();
        self.observe(newest);
    }

    fn require_member(&self) -> Result<(), CommandError> {
        match self.status() {
            GroupStatus::Member => Ok(()),
            GroupStatus::Revoked => Err(CommandError::Revoked),
            GroupStatus::Uninitialized { .. } => Err(CommandError::NotInitialized),
        }
    }

    fn require_uninitialized(&self) -> Result<(), CommandError> {
        match self.status() {
            GroupStatus::Uninitialized { .. } => Ok(()),
            GroupStatus::Revoked => Err(CommandError::Revoked),
            GroupStatus::Member => Err(CommandError::AlreadyInitialized),
        }
    }

    fn set_pause(&mut self, pause: Option<Pause>) {
        self.state_changed |= self.pause != pause;
        self.pause = pause;
    }

    /// Whether texts from here may go to the group.
    fn require_sending(&self) -> Result<(), CommandError> {
        match (self.pause, self.direction) {
            (Some(_), _) => Err(CommandError::Paused),
            (None, Direction::ReceiveOnly) => Err(CommandError::ReceiveOnly),
            (None, Direction::Both | Direction::SendOnly) => Ok(()),
        }
    }

    /// Whether texts from the group may go to the clipboard here.
    fn is_receiving(&self) -> bool {
        self.pause.is_none() && self.direction != Direction::SendOnly
    }

    // --- local clipboard -------------------------------------------------

    fn on_clipboard_changed(
        &mut self,
        text: ClipText,
        sensitivity: Sensitivity,
        out: &mut Vec<Action>,
    ) {
        let hash = ContentHash::of(text.as_str());
        if self.is_own_write(hash) || self.status() != GroupStatus::Member {
            return;
        }
        if self.require_sending().is_err() {
            self.counters.ignored += 1;
            return;
        }
        match check_local_text(&text, sensitivity) {
            Err(Refusal::Sensitive) => self.counters.sensitive += 1,
            Err(Refusal::TooLarge) => self.counters.too_large += 1,
            Err(Refusal::Empty) => {}
            Ok(()) => {
                if sensitivity == Sensitivity::Unknown {
                    self.counters.unknown_sensitivity += 1;
                }
                if self.add_local_text(text, out).is_err() {
                    self.counters.clock_exhausted += 1;
                    out.push(Action::Event(Event::ClockExhausted));
                }
            }
        }
    }

    /// Without an `image`, it is too large.
    fn on_image_copied(
        &mut self,
        image: Option<&Image>,
        sensitivity: Sensitivity,
        out: &mut Vec<Action>,
    ) {
        let written = self.written_image;
        let is_own = image.is_some_and(|image| {
            // Nothing else has been in the clipboard since.
            self.is_own_write(image.hash()) || written == Some(image.hash())
        });
        if is_own {
            self.written_image = written;
            return;
        }
        self.settle_writes();
        if self.status() != GroupStatus::Member || !self.images {
            return;
        }
        if self.require_sending().is_err() {
            self.counters.ignored += 1;
            return;
        }
        if sensitivity == Sensitivity::Sensitive {
            self.counters.sensitive += 1;
            return;
        }
        let check = image.map(|image| image.info().check().map(|()| image));
        match check.unwrap_or(Err(ItemError::TooLarge)) {
            Err(ItemError::TooLarge) => {
                self.counters.too_large += 1;
                out.push(Action::Event(Event::ImageTooLarge));
            }
            Err(_) => {}
            Ok(image) => {
                if sensitivity == Sensitivity::Unknown {
                    self.counters.unknown_sensitivity += 1;
                }
                let item = |ts| Item::image(ts, image);
                if self.add_local(image.hash(), item, out).is_err() {
                    self.counters.clock_exhausted += 1;
                    out.push(Action::Event(Event::ClockExhausted));
                }
                // Forgotten again right away if it did not become an item.
                self.store.insert(image.clone());
            }
        }
    }

    /// No report about an older write can come any more. Backends rarely report our own images, so
    /// these writes would stay here, and the next copy of such an image would be taken for the
    /// report.
    fn on_image_written(&mut self, hash: ContentHash) {
        if let Some(index) = self.pending_writes.iter().position(|write| *write == hash) {
            self.pending_writes.drain(..index);
        }
    }

    /// Recognises the change report caused by our own write.
    ///
    /// Comparing with the newest history entry is not enough: if two remote
    /// items arrive in quick succession, the report for the first one comes in
    /// when the second one is already the newest. Backends may skip reports
    /// for texts that were replaced right away, so a match also settles all
    /// older writes, and a foreign text settles all of them.
    fn is_own_write(&mut self, hash: ContentHash) -> bool {
        match self.pending_writes.iter().position(|write| *write == hash) {
            Some(index) => {
                self.pending_writes.drain(..=index);
                true
            }
            None => {
                self.settle_writes();
                false
            }
        }
    }

    /// Something else is in the clipboard now, so nothing is to come of what was written before.
    fn settle_writes(&mut self) {
        self.pending_writes.clear();
        self.written_image = None;
    }

    fn add_local_text(
        &mut self,
        text: ClipText,
        out: &mut Vec<Action>,
    ) -> Result<(), crate::ClockExhausted> {
        let hash = ContentHash::of(text.as_str());
        self.add_local(hash, |ts| Item::text(ts, text), out)
    }

    /// Makes something copied here the newest item, unless it is that already.
    fn add_local(
        &mut self,
        hash: ContentHash,
        item: impl FnOnce(LamportTs) -> Item,
        out: &mut Vec<Action>,
    ) -> Result<(), crate::ClockExhausted> {
        if self.history.top_hash() == Some(hash) {
            return Ok(());
        }
        let item = item(self.tick()?);
        let membership = &self.membership;
        self.history
            .merge(vec![item.clone()], |origin| membership.is_member(origin));
        self.newest_top = Some(item.ts);
        self.push_item(None, item, out);
        Ok(())
    }

    /// The entry of the history that `selection` names.
    pub fn find(&self, selection: &Selection) -> Result<&Item, CommandError> {
        let items = self.history.items();
        match selection {
            Selection::Number(number) => number
                .checked_sub(1)
                .and_then(|index| items.get(index))
                .ok_or(CommandError::NoSuchNumber(items.len())),
            Selection::Hash(prefix) => {
                let mut matching = items.iter().filter(|item| prefix.matches(&item.hash));
                match (matching.next(), matching.next()) {
                    (Some(item), None) => Ok(item),
                    (None, _) => Err(CommandError::NoSuchHash),
                    (Some(_), Some(_)) => Err(CommandError::AmbiguousHash),
                }
            }
        }
    }

    /// Replaces the content of the local clipboard and expects a report about it.
    fn write_clipboard(&mut self, text: ClipText, out: &mut Vec<Action>) {
        self.expect_report(ContentHash::of(text.as_str()));
        self.written_image = None;
        out.push(Action::WriteClipboard(text));
    }

    fn write_image(&mut self, image: Image, out: &mut Vec<Action>) {
        self.expect_report(image.hash());
        self.written_image = Some(image.hash());
        out.push(Action::WriteImage(image));
    }

    fn expect_report(&mut self, hash: ContentHash) {
        if self.pending_writes.len() == MAX_PENDING_WRITES {
            self.pending_writes.pop_front();
        }
        self.pending_writes.push_back(hash);
    }

    // --- images ------------------------------------------------------------

    /// Copies an image from the history again.
    fn copy_image(
        &mut self,
        image: Image,
        out: &mut Vec<Action>,
    ) -> Result<(), crate::ClockExhausted> {
        if self.require_sending().is_ok() {
            // Does nothing if it is at the top already.
            self.add_local(image.hash(), |ts| Item::image(ts, &image), out)?;
        }
        self.write_image(image, out);
        Ok(())
    }

    /// The user wants an image that is not here.
    fn choose_image(
        &mut self,
        hash: ContentHash,
        info: ImageInfo,
        out: &mut Vec<Action>,
    ) -> Result<(), CommandError> {
        if self.sources(hash).is_empty() {
            return Err(CommandError::NoImage);
        }
        self.stop_wanting(|wanted| wanted.is_chosen && wanted.hash != hash, out);
        if let Some(wanted) = self.wanted.iter_mut().find(|it| it.hash == hash) {
            wanted.is_chosen = true;
            // The user may know that something has changed since.
            wanted.failed.clear();
            wanted.is_reported = false;
        } else {
            self.want(hash, info, true);
        }
        Ok(())
    }

    fn want(&mut self, hash: ContentHash, info: ImageInfo, is_chosen: bool) {
        self.wanted.push(Wanted {
            hash,
            info,
            is_chosen,
            request: None,
            failed: BTreeSet::new(),
            is_reported: false,
        });
    }

    fn stop_wanting(&mut self, which: impl Fn(&Wanted) -> bool, out: &mut Vec<Action>) {
        self.wanted.retain(|wanted| {
            let stop = which(wanted);
            if let (true, Some(request)) = (stop, wanted.request) {
                out.push(Action::CancelFetch { id: request.id });
            }
            !stop
        });
    }

    /// Connected devices that should have the image, those without a relay in between first.
    fn sources(&self, hash: ContentHash) -> Vec<(DeviceId, bool)> {
        let item = self.history.items().iter().find(|item| item.hash == hash);
        let ts = item.map(|item| item.ts);
        let sources = self.active().filter(move |(_, peer)| {
            peer.wire == Wire::Second && ts.is_some_and(|ts| peer.knows.contains(&ts))
        });
        let mut sources: Vec<_> = sources.map(|(id, peer)| (id, peer.is_relayed)).collect();
        sources.sort_by_key(|(_, is_relayed)| *is_relayed);
        sources
    }

    fn on_image_fetched(
        &mut self,
        id: u64,
        result: Result<Image, FetchError>,
        out: &mut Vec<Action>,
    ) {
        let is_answered = |wanted: &Wanted| wanted.request.is_some_and(|it| it.id == id);
        let Some(position) = self.wanted.iter().position(is_answered) else {
            // It is not wanted any more.
            return;
        };
        let wanted = &mut self.wanted[position];
        let Some(request) = wanted.request.take() else {
            return;
        };
        let fits = |image: &Image| image.hash() == wanted.hash && image.info() == wanted.info;
        let result = match result {
            Ok(image) if !fits(&image) => Err(FetchError::Invalid("it is another image")),
            result => result,
        };
        match result {
            Err(error) => {
                wanted.failed.insert(request.from);
                if matches!(error, FetchError::Invalid(_)) {
                    let peer = request.from;
                    out.push(Action::Event(Event::ImageRefused { peer, error }));
                }
            }
            Ok(image) => {
                let is_chosen = self.wanted.remove(position).is_chosen;
                self.store.insert(image.clone());
                let is_newest = self.history.top_hash() == Some(image.hash());
                if is_chosen {
                    if self.copy_image(image, out).is_err() {
                        out.push(Action::Event(Event::ClockExhausted));
                    }
                } else if is_newest && self.is_receiving() {
                    self.write_image(image, out);
                }
            }
        }
    }

    /// Forgets what belongs to no item any more, and asks for what is missing.
    fn look_after_images(&mut self, out: &mut Vec<Action>) {
        let items = self.history.items().iter();
        let present: BTreeSet<_> = items.clone().map(|item| item.hash).collect();
        let known: BTreeSet<_> = items.map(|item| item.ts).collect();
        self.store.retain(|hash| present.contains(&hash));
        for peer in self.peers.values_mut() {
            // Until the opening is over, it may have announced items that are still to come.
            if peer.phase == Phase::Active {
                peer.knows.retain(|ts| known.contains(ts));
            }
        }
        let is_receiving = self.is_receiving();
        let is_over = |it: &Wanted| !present.contains(&it.hash) || !(it.is_chosen || is_receiving);
        self.stop_wanting(is_over, out);

        for mut wanted in std::mem::take(&mut self.wanted) {
            // A device that connects again gets another chance.
            wanted.failed.retain(|peer| self.peers.contains_key(peer));
            if let Some(request) = wanted.request {
                if self.peers.contains_key(&request.from) {
                    self.wanted.push(wanted);
                    continue;
                }
                out.push(Action::CancelFetch { id: request.id });
                wanted.request = None;
            }
            if self.saves_data && !wanted.is_chosen {
                self.wanted.push(wanted);
                continue;
            }
            let (hash, info) = (wanted.hash, wanted.info);
            let mut sources = self.sources(hash);
            sources.retain(|(id, _)| !wanted.failed.contains(id));
            let is_cheap = wanted.is_chosen || info.bytes <= MAX_RELAYED_BYTES;
            let source = sources
                .iter()
                .find(|(_, is_relayed)| is_cheap || !is_relayed);
            if let Some((from, _)) = source {
                self.last_request += 1;
                let (id, from) = (self.last_request, *from);
                wanted.request = Some(Request { id, from });
                out.push(Action::FetchImage {
                    id,
                    from,
                    hash,
                    info,
                });
            } else if sources.is_empty() && (wanted.is_chosen || !wanted.failed.is_empty()) {
                if !std::mem::replace(&mut wanted.is_reported, true) {
                    out.push(Action::Event(Event::ImageUnavailable));
                }
                if wanted.is_chosen {
                    // The user has to ask again.
                    continue;
                }
                // The newest item may still come from a device that connects later.
            }
            self.wanted.push(wanted);
        }
    }

    // --- connections -----------------------------------------------------

    fn on_connected(&mut self, peer: DeviceId, wire: Wire, out: &mut Vec<Action>) {
        if !self.allowed_peers().contains(&peer) {
            out.push(Action::Disconnect {
                peer,
                reason: ByeReason::NotMember,
            });
            return;
        }
        let hello = self.hello(wire);
        self.peers.insert(
            peer,
            Peer {
                wire,
                about: None,
                is_relayed: true,
                knows: BTreeSet::new(),
                phase: Phase::AwaitHello,
                announced_membership: hello.membership,
                announced_clear: hello.cleared_up_to,
                announced_too_much: false,
            },
        );
        self.send(peer, Message::Hello(hello), out);
    }

    fn hello(&self, wire: Wire) -> Hello {
        // The first version must not notice that there are images.
        let items = self.history.items().iter();
        let items = items.filter(|item| wire == Wire::Second || item.as_text().is_some());
        Hello {
            version: wire.number(),
            name: self.name.clone(),
            counter: self.clock.counter(),
            cleared_up_to: self.history.cleared_up_to(),
            history: items.map(|item| item.ts).collect(),
            membership: self.membership.digest(),
            capabilities: if self.images {
                Capabilities::RECEIVES_IMAGES
            } else {
                Capabilities::NONE
            },
            kind: self.kind,
            app: self.app.clone(),
        }
    }

    fn on_message(&mut self, from: DeviceId, wire: Wire, message: Message, out: &mut Vec<Action>) {
        // Messages may still be in flight when a connection is given up.
        let peer = self.peers.get(&from).filter(|peer| peer.wire == wire);
        let Some(phase) = peer.map(|peer| peer.phase.clone()) else {
            return;
        };
        match (phase, message) {
            (_, Message::Bye { .. }) => {
                self.peers.remove(&from);
            }
            (Phase::AwaitHello, Message::Hello(hello)) => self.on_hello(from, hello, out),
            (Phase::Active, Message::Hello(hello)) => self.on_repeated_hello(from, &hello, out),
            (
                Phase::AwaitRecords {
                    known,
                    cleared_up_to,
                },
                Message::MembershipRecords(records),
            ) => {
                self.on_records(from, records, out);
                // The records may have ended the relationship.
                if self.peers.contains_key(&from) {
                    self.activate(from, &known, cleared_up_to, out);
                }
            }
            (Phase::Active, Message::MembershipRecords(records)) => {
                self.on_records(from, records, out);
            }
            (Phase::Active, Message::HistoryItems(items)) => self.on_items(from, items, out),
            (Phase::Active, Message::ItemPush(item)) => self.on_items(from, vec![item], out),
            (Phase::Active, Message::ClearHistory { up_to }) => {
                self.observe(up_to.counter);
                self.raise_clear_mark(up_to, Some(from), out);
            }
            _ => self.violation(from, "unexpected message", out),
        }
    }

    /// Checks what applies to every `Hello`. Returns whether to go on.
    fn accept_hello(&mut self, from: DeviceId, hello: &Hello, out: &mut Vec<Action>) -> bool {
        let Some(peer) = self.peers.get_mut(&from) else {
            return false;
        };
        let expected = peer.wire.number();
        if hello.version == expected {
            peer.about = Some(About {
                protocol: expected,
                capabilities: hello.capabilities,
                kind: hello.kind,
                app: hello.app.clone(),
            });
        }
        if hello.version > expected {
            out.push(Action::Event(Event::OtherVersion {
                peer: from,
                gap: VersionGap::Newer,
                address: None,
            }));
            // Versions before this one expect the same answer as to any other violation.
            self.disconnect(from, ByeReason::ProtocolError, out);
            return false;
        }
        if hello.version != expected {
            self.violation(from, "unsupported protocol version", out);
            return false;
        }
        let clear_counter = hello.cleared_up_to.map_or(0, |ts| ts.counter);
        self.observe(hello.counter.max(clear_counter));
        true
    }

    /// The peer lost items to a revocation and says what it still has.
    fn on_repeated_hello(&mut self, from: DeviceId, hello: &Hello, out: &mut Vec<Action>) {
        if self.accept_hello(from, hello, out) {
            if let Some(up_to) = hello.cleared_up_to {
                self.raise_clear_mark(up_to, Some(from), out);
            }
            self.send_missing_items(from, &hello.history, out);
        }
    }

    fn on_hello(&mut self, from: DeviceId, hello: Hello, out: &mut Vec<Action>) {
        if !self.accept_hello(from, &hello, out) {
            return;
        }

        // Compare with what our own Hello said, not with the current digest:
        // both ends must reach the same verdict on whether records follow.
        let announced = self.peers.get(&from).map(|peer| peer.announced_membership);
        if announced == Some(hello.membership) {
            self.activate(from, &hello.history, hello.cleared_up_to, out);
        } else {
            self.send_records(from, out);
            if let Some(peer) = self.peers.get_mut(&from) {
                peer.phase = Phase::AwaitRecords {
                    known: hello.history,
                    cleared_up_to: hello.cleared_up_to,
                };
            }
        }
    }

    /// Membership is settled: exchange history and enter the steady state.
    fn activate(
        &mut self,
        peer: DeviceId,
        known: &[LamportTs],
        cleared_up_to: Option<LamportTs>,
        out: &mut Vec<Action>,
    ) {
        if let Some(up_to) = cleared_up_to {
            self.raise_clear_mark(up_to, Some(peer), out);
        }
        let Some(state) = self.peers.get_mut(&peer) else {
            return;
        };
        state.phase = Phase::Active;
        state.knows.extend(known);
        let wire = state.wire;
        let announced_too_much = std::mem::take(&mut state.announced_too_much);

        // Catch up on changes made since our Hello went out.
        let clear_mark = self.history.cleared_up_to();
        let stale_clear = clear_mark > state.announced_clear.max(cleared_up_to);
        let stale_membership = state.announced_membership != self.membership.digest();
        if stale_membership {
            self.send_records(peer, out);
        }
        if let (true, Some(up_to)) = (stale_clear, clear_mark) {
            self.send(peer, Message::ClearHistory { up_to }, out);
        }
        self.send_missing_items(peer, known, out);
        if announced_too_much {
            self.send(peer, Message::Hello(self.hello(wire)), out);
        }
    }

    /// Sends what is not in `known`, the list from the peer's `Hello`.
    fn send_missing_items(&mut self, peer: DeviceId, known: &[LamportTs], out: &mut Vec<Action>) {
        let Some(state) = self.peers.get_mut(&peer) else {
            return;
        };
        let missing = self.history.items().iter();
        let missing = missing.filter(|item| !known.contains(&item.ts) && state.receives(item));
        let missing: Vec<_> = missing.cloned().collect();
        state.knows.extend(missing.iter().map(|item| item.ts));
        for batch in Message::history_batches(missing) {
            self.send(peer, batch, out);
        }
    }

    fn violation(&mut self, peer: DeviceId, problem: &str, out: &mut Vec<Action>) {
        out.push(Action::Event(Event::ProtocolViolation {
            peer,
            problem: problem.to_owned(),
        }));
        self.disconnect(peer, ByeReason::ProtocolError, out);
    }

    fn disconnect(&mut self, peer: DeviceId, reason: ByeReason, out: &mut Vec<Action>) {
        if self.peers.remove(&peer).is_some() {
            out.push(Action::Disconnect { peer, reason });
        }
    }

    /// Connected devices that finished the opening exchange.
    fn active(&self) -> impl Iterator<Item = (DeviceId, &Peer)> {
        let peers = self.peers.iter().map(|(id, peer)| (*id, peer));
        peers.filter(|(_, peer)| peer.phase == Phase::Active)
    }

    fn send_to_active(&self, except: Option<DeviceId>, message: Message, out: &mut Vec<Action>) {
        let to = self.active().filter(|(id, _)| Some(*id) != except);
        self.send_to(to.map(|(id, _)| id).collect(), message, out);
    }

    /// Tells everyone about a new item who can have it.
    fn push_item(&mut self, except: Option<DeviceId>, item: Item, out: &mut Vec<Action>) {
        let to = self.active().filter(|(id, _)| Some(*id) != except);
        let to = to.filter(|(_, peer)| peer.receives(&item));
        let to: Vec<_> = to.map(|(id, _)| id).collect();
        for id in &to {
            if let Some(peer) = self.peers.get_mut(id) {
                peer.knows.insert(item.ts);
            }
        }
        self.send_to(to, Message::ItemPush(item), out);
    }

    fn send(&self, to: DeviceId, message: Message, out: &mut Vec<Action>) {
        self.send_to(vec![to], message, out);
    }

    /// Sends a message to connected devices, to each in the version of its connection.
    fn send_to(&self, to: Vec<DeviceId>, message: Message, out: &mut Vec<Action>) {
        let wire = |id: &DeviceId| self.peers.get(id).map(|peer| peer.wire);
        let (second, first): (Vec<_>, Vec<_>) = to
            .into_iter()
            .partition(|id| wire(id) == Some(Wire::Second));
        if !first.is_empty()
            && let Some(message) = message.to_first_version()
        {
            out.push(Action::Send { to: first, message });
        }
        if !second.is_empty() {
            out.push(Action::SendV2 {
                to: second,
                message,
            });
        }
    }

    // --- history ---------------------------------------------------------

    /// Merges items from a peer. New ones are passed on, so that devices reach
    /// each other's items even if they are not directly connected.
    fn on_items(&mut self, from: DeviceId, items: Vec<Item>, out: &mut Vec<Action>) {
        let mut accepted = Vec::new();
        for item in items {
            let is_member = self.membership.is_member(&item.origin);
            let verdict = item.validate().and(if !is_member {
                Err(ItemError::OriginNotMember)
            } else if item.as_image().is_some() && !self.images {
                Err(ItemError::UnwantedImage)
            } else {
                Ok(())
            });
            match verdict {
                Ok(()) => {
                    self.observe(item.ts.counter);
                    if let Some(peer) = self.peers.get_mut(&from) {
                        peer.knows.insert(item.ts);
                    }
                    accepted.push(item);
                }
                Err(error) => {
                    out.push(Action::Event(Event::ItemDropped { peer: from, error }));
                }
            }
        }

        let membership = &self.membership;
        let added = self
            .history
            .merge(accepted, |origin| membership.is_member(origin));
        for item in added {
            self.push_item(Some(from), item, out);
        }
        let Some(top) = self
            .history
            .top()
            .filter(|top| Some(top.ts) > self.newest_top)
        else {
            return;
        };
        self.newest_top = Some(top.ts);
        if top.origin == self.id || !self.is_receiving() {
            return;
        }
        let hash = top.hash;
        match top.content.clone() {
            Content::Text(text) => self.write_clipboard(text, out),
            Content::Image(info) => {
                if let Some(image) = self.store.get(hash).cloned() {
                    self.write_image(image, out);
                    return;
                }
                self.stop_wanting(|wanted| !wanted.is_chosen && wanted.hash != hash, out);
                if self.wanted.iter().all(|wanted| wanted.hash != hash) {
                    self.want(hash, info, false);
                }
            }
        }
    }

    fn raise_clear_mark(
        &mut self,
        up_to: LamportTs,
        from: Option<DeviceId>,
        out: &mut Vec<Action>,
    ) {
        if self.history.clear(up_to) {
            self.state_changed = true;
            self.send_to_active(from, Message::ClearHistory { up_to }, out);
        }
    }

    // --- membership ------------------------------------------------------

    fn revoke(
        &mut self,
        device: DeviceId,
        cascade: bool,
        out: &mut Vec<Action>,
    ) -> Result<(), CommandError> {
        let mut targets = Vec::new();
        if self.membership.is_member(&device) {
            targets.push(device);
        }
        // Cascading also works after the device itself was revoked, which is
        // when stray devices it introduced tend to be discovered.
        if cascade {
            targets.extend(self.membership.introduced_by(&device, &self.id));
        }
        if targets.is_empty() {
            return Err(if self.membership.is_revoked(&device) {
                CommandError::DeviceRevoked
            } else {
                CommandError::NotMember
            });
        }
        let mut records = Vec::new();
        for target in targets {
            let ts = self.tick()?;
            records.push(Record::revoke(&self.key, target, ts));
        }
        self.add_records(records, out)
    }

    /// Adds records signed by this device.
    fn add_records(
        &mut self,
        records: impl IntoIterator<Item = Record>,
        out: &mut Vec<Action>,
    ) -> Result<(), CommandError> {
        let change = self.membership.merge(records)?;
        self.after_membership_change(&change, None, out);
        Ok(())
    }

    fn on_records(&mut self, from: DeviceId, records: Vec<Record>, out: &mut Vec<Action>) {
        if self.joining == Some(from) {
            self.adopt_group(from, records, out);
            return;
        }
        // If the peer already has everything we have, it will also have the
        // union once we merged its records, and needs no copy of it.
        let up_to_date = self
            .peers
            .get(&from)
            .is_some_and(|peer| peer.announced_membership == self.membership.digest());
        match self.membership.merge(records) {
            Ok(change) => {
                if change.rejected > 0 {
                    out.push(Action::Event(Event::RecordsDropped {
                        peer: from,
                        count: change.rejected,
                    }));
                }
                let digest = self.membership.digest();
                if let (true, Some(peer)) = (up_to_date, self.peers.get_mut(&from)) {
                    peer.announced_membership = digest;
                }
                self.after_membership_change(&change, Some(from), out);
            }
            Err(error) => {
                out.push(Action::Event(Event::MembershipRefused {
                    peer: from,
                    error,
                }));
                self.disconnect(from, ByeReason::ProtocolError, out);
            }
        }
    }

    /// Takes over the group of the member this device joins through.
    fn adopt_group(&mut self, sponsor: DeviceId, records: Vec<Record>, out: &mut Vec<Action>) {
        self.joining = None;
        self.state_changed = true;
        match Membership::adopt(records, &[self.id, sponsor]) {
            Ok(membership) => {
                self.membership = membership;
                self.observe_records();
                let digest = self.membership.digest();
                if let Some(peer) = self.peers.get_mut(&sponsor) {
                    peer.announced_membership = digest;
                }
                self.report_joined(vec![self.id], out);
            }
            Err(error) => {
                self.addresses.clear();
                out.push(Action::Event(Event::JoinFailed {
                    peer: sponsor,
                    error,
                }));
                self.disconnect(sponsor, ByeReason::ProtocolError, out);
            }
        }
    }

    fn after_membership_change(
        &mut self,
        change: &MembershipChange,
        from: Option<DeviceId>,
        out: &mut Vec<Action>,
    ) {
        if !change.changed {
            return;
        }
        self.state_changed = true;
        self.observe_records();
        self.report_joined(change.joined.clone(), out);
        for revocation in &change.revoked {
            out.push(Action::Event(Event::DeviceRevoked {
                device: revocation.device,
                issuer: revocation.issuer,
            }));
        }

        // Tell everyone before cutting anyone off, so that a revoked device
        // that is connected right now learns about it.
        let receivers: Vec<_> = self
            .peers
            .iter()
            .filter(|(id, peer)| Some(**id) != from && peer.phase == Phase::Active)
            .map(|(id, _)| *id)
            .collect();
        for peer in receivers {
            self.send_records(peer, out);
        }

        let revoked = self.membership.is_revoked(&self.id);
        if revoked && change.revoked.iter().any(|r| r.device == self.id) {
            out.push(Action::Event(Event::LocalDeviceRevoked));
        }
        let allowed = self.allowed_peers();
        self.addresses.retain(|device, _| allowed.contains(device));
        let reason = if revoked {
            ByeReason::SenderRevoked
        } else {
            ByeReason::NotMember
        };
        let connected: Vec<_> = self.peers.keys().copied().collect();
        for peer in connected {
            if !allowed.contains(&peer) {
                self.disconnect(peer, reason, out);
            }
        }
        if !change.revoked.is_empty() {
            self.drop_revoked_items(out);
        }
    }

    /// Applies a revocation to the history.
    ///
    /// Dropping items is not enough for members to agree again: the items of the
    /// revoked device may have pushed older ones out of the history here, but not
    /// elsewhere. A repeated `Hello` tells the other members what is left, and
    /// they send what is missing. They know of the revocation by then, because
    /// the records were sent first. Peers still in the opening exchange hear
    /// about it at its end.
    fn drop_revoked_items(&mut self, out: &mut Vec<Action>) {
        let membership = &self.membership;
        self.history
            .retain_members(|origin| membership.is_member(origin));
        for wire in [Wire::First, Wire::Second] {
            let to = self.active().filter(|(_, peer)| peer.wire == wire);
            let to = to.map(|(id, _)| id).collect();
            self.send_to(to, Message::Hello(self.hello(wire)), out);
        }
        for peer in self.peers.values_mut() {
            peer.announced_too_much = peer.phase != Phase::Active;
        }
    }

    fn report_joined(&self, devices: Vec<DeviceId>, out: &mut Vec<Action>) {
        for device in devices {
            if let Some(member) = self.membership.joined(&device) {
                out.push(Action::Event(Event::DeviceJoined {
                    device,
                    name: member.name.clone(),
                    introducer: member.introducer,
                    introducer_revoked: self.membership.is_revoked(&member.introducer),
                }));
            }
        }
    }

    fn send_records(&mut self, peer: DeviceId, out: &mut Vec<Action>) {
        let records = self.membership.records().cloned().collect();
        self.send(peer, Message::MembershipRecords(records), out);
        let digest = self.membership.digest();
        if let Some(state) = self.peers.get_mut(&peer) {
            state.announced_membership = digest;
        }
    }
}
