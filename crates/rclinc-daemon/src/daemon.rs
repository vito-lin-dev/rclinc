//! The running daemon: one task that feeds the engine and does what it says.

use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Context;
use rclinc_client::JoinProblem;
use rclinc_clipboard::{
    ClipboardBackend, ClipboardChange, CopiedImage, Health, OnChange,
    notify::{Notice, Notifier},
    platform::ControlListener,
};
use rclinc_core::{
    Action, Command, CommandError, ContentHash, DeviceId, DeviceName, Direction, Engine, Event,
    GroupStatus, Input, PAIRING_WINDOW, PairingCode, Pause, PeerAddr, Selection, Severity,
    VersionGap,
    v2::{AppVersion, DeviceKind},
};
use rclinc_net::{
    EndpointAddr, Events, JoinError, NetConfig, NetEvent, Network, PathKind, Peers, Progress,
    RelayChoice,
};
use tokio::{
    sync::{mpsc, oneshot},
    task::{JoinError as JoinTaskError, JoinHandle, JoinSet},
    time::Instant,
};

use crate::{
    DataDir,
    changes::{Devices, Sharing, Snapshot},
    control::{
        self, ClipboardReport, Diagnosis, PairingReport, PeerReport, PendingRequest, RelayReport,
        Request, Response, StatusReport,
    },
    events::EventLog,
    images::Images,
    notices::{self, Limiter},
    report,
    subscribers::Subscribers,
    versions::Versions,
};

/// The system clock can be changed, and sleeping stands still on some systems while
/// the computer sleeps. So a pause looks at the clock at least this often.
const CLOCK_CHECK: Duration = Duration::from_secs(5);

/// The state of the clipboard and the path of a connection change without telling us. As
/// long as somebody is watching, we look this often.
const CHANGE_CHECK: Duration = Duration::from_secs(1);

/// So many notices are kept in case the client that should have shown them cannot. More
/// would not be shown one by one anyway.
const MAX_ENTRUSTED: usize = 20;

/// Creates the clipboard backend once the receiver of its reports is known.
pub type ClipboardFactory = Box<dyn FnOnce(OnChange) -> Box<dyn ClipboardBackend> + Send>;

/// What a daemon needs to start.
pub struct DaemonSetup {
    /// Key, state and settings.
    pub data_dir: DataDir,
    /// The clipboard to synchronise.
    pub clipboard: ClipboardFactory,
    /// How to reach other devices.
    pub network: NetConfig,
    /// Which way texts travel.
    pub direction: Direction,
    /// Whether to synchronise images, if the clipboard can.
    pub images: bool,
    /// Tells the user about changes to the group.
    pub notifier: Box<dyn Notifier>,
}

/// How long a daemon may take to connect to a relay.
const RELAY_PATIENCE: Duration = Duration::from_secs(30);

/// Handle to a running daemon. Dropping it without [`Daemon::stop`] stops the
/// daemon as well, but does not wait for it.
#[derive(Debug)]
pub struct Daemon {
    stop: oneshot::Sender<()>,
    task: JoinHandle<anyhow::Result<()>>,
    address: EndpointAddr,
}

impl Daemon {
    /// Starts a daemon. Works without any network connection.
    pub async fn start(setup: DaemonSetup) -> anyhow::Result<Self> {
        let DaemonSetup {
            data_dir,
            clipboard,
            network,
            direction,
            images,
            notifier,
        } = setup;
        let key = data_dir.load_or_create_key()?;
        let state = data_dir.load_state(&key)?;
        let mut engine =
            Engine::new(key.clone(), state).context("the state file is inconsistent")?;
        engine.set_direction(direction);
        engine.introduce(DeviceKind::Desktop, app_version());
        let listener = ControlListener::bind(data_dir.path())
            .await
            .context("cannot open the control channel")?;
        let settings = network;
        let (network, net_events) = Network::start(&key, &settings).await?;
        let address = network.local_addr();

        let (change_sender, changes) = mpsc::unbounded_channel();
        let from_backend = change_sender.clone();
        let clipboard = clipboard(Arc::new(move |change| {
            let _ = from_backend.send(FromClipboard::Changed(change));
        }));
        engine.set_images(images && clipboard.handles_images());
        let subscribers = Subscribers::default();
        let (request_sender, requests) = mpsc::channel(16);
        let server = tokio::spawn(control::serve(
            listener,
            request_sender,
            subscribers.clone(),
        ));
        let (stop, stopped) = oneshot::channel();

        let running = Running {
            data_dir,
            engine,
            network,
            settings,
            clipboard,
            to_self: change_sender,
            resuming: None,
            resumes: 0,
            events: EventLog::default(),
            notifier,
            limiter: Limiter::default(),
            entrusted: VecDeque::new(),
            sponsoring: None,
            joins: JoinSet::new(),
            join_problem: None,
            peers: Peers::default(),
            started: Instant::now(),
            program: std::env::current_exe()
                .ok()
                .map(|path| path.display().to_string()),
            subscribers,
            announced: None,
            versions: Versions::default(),
            images: Images::default(),
        };
        tracing::info!(id = %running.engine.id(), "daemon started");
        let task = tokio::spawn(async move {
            let subscribers = running.subscribers.clone();
            let (data_dir, result) = running.run(net_events, changes, requests, stopped).await;
            subscribers.close();
            server.abort();
            let _ = server.await;
            // The socket is gone. Giving up the lock any earlier would let us
            // remove the socket of the next daemon.
            drop(data_dir);
            result
        });
        Ok(Self {
            stop,
            task,
            address,
        })
    }

    /// Addresses under which daemons on this machine can reach this one.
    pub fn address(&self) -> EndpointAddr {
        self.address.clone()
    }

    /// Says goodbye to the other members and stops.
    pub async fn stop(self) -> anyhow::Result<()> {
        let _ = self.stop.send(());
        self.task.await.context("the daemon crashed")?
    }

    /// Waits until the daemon fails or `shutdown` completes, then stops it.
    pub async fn run_until(
        mut self,
        shutdown: impl Future<Output = std::io::Result<()>>,
    ) -> anyhow::Result<()> {
        tokio::select! {
            result = &mut self.task => result.context("the daemon crashed")?,
            result = shutdown => {
                result.context("cannot listen for signals")?;
                self.stop().await
            }
        }
    }
}

/// What comes from the clipboard backend, in the order in which it happened.
enum FromClipboard {
    Changed(ClipboardChange),
    /// The image with this hash is there.
    ImageWritten(ContentHash),
    /// Nothing from before the attempt to resume with this number will come any more.
    Settled(u64),
}

/// A pause that is about to end.
struct Resuming {
    number: u64,
    /// Those who asked for it.
    senders: Vec<oneshot::Sender<Response>>,
}

struct Running {
    data_dir: DataDir,
    engine: Engine,
    network: Network,
    /// What the network was started with.
    settings: NetConfig,
    started: Instant,
    /// Where the program is. Linux gives another answer once an update has replaced it.
    program: Option<String>,
    clipboard: Box<dyn ClipboardBackend>,
    to_self: mpsc::UnboundedSender<FromClipboard>,
    resuming: Option<Resuming>,
    /// How many attempts to resume there were.
    resumes: u64,
    events: EventLog,
    notifier: Box<dyn Notifier>,
    limiter: Limiter,
    /// Notices that a subscriber should have shown, with the number of their event, in case it
    /// cannot.
    entrusted: VecDeque<(u64, Notice)>,
    /// What the network was last told.
    peers: Peers,
    /// The pairing code handed out last.
    sponsoring: Option<Sponsoring>,
    /// An attempt to pair by entering a code. At most one.
    joins: JoinSet<Joined>,
    /// Why the last one failed.
    join_problem: Option<JoinProblem>,
    subscribers: Subscribers,
    /// What the subscribers know, if there are any.
    announced: Option<Snapshot>,
    versions: Versions,
    images: Images,
}

/// How an attempt to pair by entering a code has ended.
struct Joined {
    result: Result<PeerAddr, JoinError>,
    /// How this device is called now.
    name: DeviceName,
    sender: oneshot::Sender<Response>,
}

struct Sponsoring {
    closes_at: Instant,
    /// Set once the code has been used.
    outcome: Option<PairingReport>,
}

impl Sponsoring {
    fn report(&self, now: Instant) -> PairingReport {
        match &self.outcome {
            Some(outcome) => outcome.clone(),
            None if now < self.closes_at => PairingReport::Waiting,
            None => PairingReport::Expired,
        }
    }
}

impl Running {
    async fn run(
        mut self,
        mut net_events: Events,
        mut changes: mpsc::UnboundedReceiver<FromClipboard>,
        mut requests: mpsc::Receiver<PendingRequest>,
        mut stopped: oneshot::Receiver<()>,
    ) -> (DataDir, anyhow::Result<()>) {
        self.update_peers();
        // A pause that is over already ends like any other below.
        let mut step = Ok(());
        let result = loop {
            if step.is_err() {
                break step;
            }
            self.announce_changes();
            let pause = self.engine.pause();
            step = tokio::select! {
                _ = &mut stopped => break Ok(()),
                Some(event) = net_events.recv() => self.on_net_event(event),
                Some(message) = changes.recv() => match message {
                    FromClipboard::Changed(change) => self.on_clipboard_change(change),
                    FromClipboard::ImageWritten(hash) => {
                        let actions = self.engine.handle(Input::ImageWritten(hash));
                        self.perform(actions)
                    }
                    FromClipboard::Settled(number) => self.on_settled(number),
                },
                () = pause_over(pause), if self.resuming.is_none() => {
                    self.start_resuming(None);
                    Ok(())
                }
                () = reached(self.limiter.summary_at()) => {
                    let summary = self.limiter.summary(Instant::now().into_std());
                    summary.into_iter().for_each(|notice| self.notifier.send(notice));
                    Ok(())
                }
                () = tokio::time::sleep(CHANGE_CHECK), if self.announced.is_some() => Ok(()),
                Some(joined) = self.joins.join_next() => self.on_joined(joined),
                (id, result) = self.images.fetched() => {
                    let actions = self.engine.handle(Input::ImageFetched { id, result });
                    self.perform(actions)
                }
                Some((request, sender)) = requests.recv() => match request {
                    Request::PairJoin { code, peer, name } => {
                        self.start_joining(code, peer, name, sender);
                        Ok(())
                    }
                    Request::Stop => {
                        let _ = sender.send(Response::Done);
                        break Ok(());
                    }
                    Request::Command(Command::Resume) if pause.is_some() => {
                        self.start_resuming(Some(sender));
                        Ok(())
                    }
                    Request::Thumbnail(selection) => {
                        self.send_thumbnail(&selection, sender);
                        Ok(())
                    }
                    request => self.answer(request).map(|response| {
                        let _ = sender.send(response);
                    }),
                },
            };
        };
        drop(net_events);
        self.network.shutdown().await;
        tracing::info!("daemon stopped");
        (self.data_dir, result)
    }

    /// Tells the subscribers what has changed since the last time.
    fn announce_changes(&mut self) {
        if self.subscribers.is_empty() {
            self.announced = None;
            return;
        }
        let now = self.snapshot();
        if let Some(before) = &self.announced {
            for topic in before.changes(&now) {
                self.subscribers.announce(topic);
            }
        }
        self.announced = Some(now);
    }

    fn snapshot(&self) -> Snapshot {
        let status = self.status();
        let mut peers = status.peers;
        for path in peers.iter_mut().filter_map(|peer| peer.path.as_mut()) {
            // It is different every time.
            path.rtt = Duration::ZERO;
        }
        let items = self.engine.history().items().iter();
        Snapshot {
            history: items
                .map(|item| {
                    let state = |_| report::image_state(item, &self.engine, &self.images);
                    (item.ts, item.as_image().map(state))
                })
                .collect(),
            devices: Devices {
                name: status.name,
                group: status.group,
                peers,
                public_blocked: status.public_blocked,
            },
            sync: Sharing {
                direction: status.direction,
                pause: status.pause,
                dropped: [
                    status.dropped_sensitive,
                    status.dropped_too_large,
                    status.dropped_clock_exhausted,
                ],
            },
            clipboard: self.clipboard.status(),
            events: self.events.count,
            pairing: self.sponsoring.as_ref().map(|it| it.report(Instant::now())),
        }
    }

    /// Remembers what happened and tells the user if it matters and nobody else does.
    fn on_event(&mut self, event: &Event) {
        let mut is_repeated = false;
        if let Event::OtherVersion { peer, gap, .. } = event {
            if !self.versions.differ(*peer, *gap) {
                return;
            }
            is_repeated = !self.versions.tell(*peer, Instant::now().into_std());
        }
        let number = self.events.count;
        self.events
            .record(event, report::event(event, &self.engine, is_repeated));
        let is_taken = self.subscribers.takes_event(number);
        if is_repeated {
            return;
        }
        let notice = notices::describe(event, self.engine.id(), self.engine.membership());
        let Some(notice) = notice else {
            return;
        };
        if is_taken {
            if self.entrusted.len() == MAX_ENTRUSTED {
                self.entrusted.pop_front();
            }
            self.entrusted.push_back((number, notice));
        } else {
            self.tell(notice);
        }
    }

    fn tell(&mut self, notice: Notice) {
        let now = Instant::now().into_std();
        if let Some(notice) = self.limiter.offer(notice, now) {
            self.notifier.send(notice);
        }
    }

    /// Whoever wanted to show notifications cannot.
    fn take_over_notices(&mut self, event: u64) -> Response {
        self.subscribers.nobody_notifies();
        // If there are several requests, they may come in any order, so the notices before that
        // one stay.
        let from = self
            .entrusted
            .partition_point(|(number, _)| *number < event);
        for (_, notice) in self.entrusted.split_off(from) {
            self.tell(notice);
        }
        Response::Done
    }

    fn on_net_event(&mut self, event: NetEvent) -> anyhow::Result<()> {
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
                self.on_event(&Event::NonMemberRejected { device });
                return Ok(());
            }
            NetEvent::ProtocolViolation(peer, problem) => {
                self.on_event(&Event::ProtocolViolation { peer, problem });
                return Ok(());
            }
            NetEvent::WrongDevice { device, address } => {
                let event = Event::WrongDevice { device, address };
                self.on_event(&event);
                return Ok(());
            }
            NetEvent::OtherVersion { device, address } => {
                self.on_event(&Event::OtherVersion {
                    peer: device,
                    gap: VersionGap::Other,
                    address,
                });
                return Ok(());
            }
            NetEvent::Paired { device, name } => return self.on_paired(device, name),
            NetEvent::PairingFailed(device, error) => {
                self.on_event(&Event::PairingFailed { device, error });
                self.finish_sponsoring(PairingReport::Failed(error.to_string()));
                return Ok(());
            }
        };
        let peer = match &input {
            Input::MessageReceived { from, .. } | Input::MessageReceivedV2 { from, .. } => {
                Some(*from)
            }
            _ => None,
        };
        let actions = self.engine.handle(input);
        // It has sent a greeting that this version understands.
        if let Some(peer) = peer.filter(|peer| self.engine.is_synced_with(peer)) {
            self.versions.fit(peer);
        }
        self.perform(actions)
    }

    /// A device entered our pairing code: make it a member, then tell it.
    fn on_paired(&mut self, device: DeviceId, name: DeviceName) -> anyhow::Result<()> {
        let result = self.engine.execute(Command::AddMember {
            device: device.into(),
            name: name.clone(),
        });
        let admitted = match result {
            Ok(actions) => {
                self.perform(actions)?;
                true
            }
            // For instance because an earlier attempt broke off at the very end. The group
            // keeps the name from then.
            Err(CommandError::AlreadyMember) => true,
            Err(error) => {
                tracing::warn!(device = %device.short(), "cannot add the paired device: {error}");
                false
            }
        };
        if admitted {
            let member = self.engine.membership().joined(&device);
            let name = member.map_or(name, |member| member.name.clone());
            self.finish_sponsoring(PairingReport::Paired { device, name });
        }
        self.network.admit(device, admitted);
        Ok(())
    }

    fn finish_sponsoring(&mut self, outcome: PairingReport) {
        if let Some(sponsoring) = &mut self.sponsoring {
            sponsoring.outcome = Some(outcome);
        }
    }

    fn start_sponsoring(&mut self) -> Response {
        let problem = match self.engine.status() {
            GroupStatus::Member => None,
            GroupStatus::Uninitialized { .. } => Some(CommandError::NotInitialized),
            GroupStatus::Revoked => Some(CommandError::Revoked),
        };
        if let Some(problem) = problem {
            return Response::Failed(problem.to_string());
        }
        self.sponsoring = Some(Sponsoring {
            closes_at: Instant::now() + PAIRING_WINDOW,
            outcome: None,
        });
        Response::PairingCode(self.network.open_pairing())
    }

    fn pairing_report(&self) -> PairingReport {
        let sponsoring = self.sponsoring.as_ref();
        sponsoring.map_or(PairingReport::Expired, |it| it.report(Instant::now()))
    }

    /// Enters a code in the background; `sender` gets the answer.
    fn start_joining(
        &mut self,
        code: PairingCode,
        sponsor: Option<PeerAddr>,
        name: Option<DeviceName>,
        sender: oneshot::Sender<Response>,
    ) {
        let problem = match self.engine.status() {
            _ if sponsor.is_some_and(|peer| peer.device == self.engine.id()) => {
                Some(CommandError::SameDevice.to_string())
            }
            GroupStatus::Member => Some(format!(
                "{}. To connect it to other devices, run `rclinc reset` first: it leaves its \
                 group and gets a new id",
                CommandError::AlreadyInitialized
            )),
            GroupStatus::Revoked => Some(CommandError::Revoked.to_string()),
            GroupStatus::Uninitialized { .. } if !self.joins.is_empty() => {
                Some("another attempt to pair is still running".to_owned())
            }
            GroupStatus::Uninitialized { .. } => None,
        };
        self.join_problem = problem.is_some().then_some(JoinProblem::NotPossible);
        if let Some(problem) = problem {
            let _ = sender.send(Response::Failed(problem));
            return;
        }
        let name = name.unwrap_or_else(|| self.engine.name().clone());
        let join = self.network.join_with_code(name.clone(), code, sponsor);
        self.joins.spawn(async move {
            // The address that worked once is worth keeping.
            let result = join.await.map(|device| match sponsor {
                Some(sponsor) => sponsor,
                None => device.into(),
            });
            Joined {
                result,
                name,
                sender,
            }
        });
    }

    /// The sponsor has added us: fetch the member list from it.
    fn on_joined(&mut self, joined: Result<Joined, JoinTaskError>) -> anyhow::Result<()> {
        let Joined {
            result,
            name,
            sender,
        } = joined.context("pairing crashed")?;
        let response = match result {
            Err(error) => {
                self.join_problem = Some(report::join_problem(&error));
                Response::Failed(error.to_string())
            }
            Ok(sponsor) => {
                // Not earlier: a failed attempt changes nothing.
                self.engine.set_name(name);
                match self.engine.execute(Command::Join(sponsor)) {
                    Err(error) => Response::Failed(error.to_string()),
                    Ok(actions) => {
                        self.perform(actions)?;
                        Response::Paired(sponsor.device)
                    }
                }
            }
        };
        let _ = sender.send(response);
        Ok(())
    }

    /// Ends the pause as soon as the clipboard backend has settled every change made
    /// during it, so that none of them passes for a later one.
    fn start_resuming(&mut self, sender: Option<oneshot::Sender<Response>>) {
        if let Some(resuming) = &mut self.resuming {
            resuming.senders.extend(sender);
            return;
        }
        self.resumes += 1;
        let number = self.resumes;
        self.resuming = Some(Resuming {
            number,
            senders: sender.into_iter().collect(),
        });
        let to_self = self.to_self.clone();
        self.clipboard.settle(Box::new(move || {
            let _ = to_self.send(FromClipboard::Settled(number));
        }));
    }

    fn on_settled(&mut self, number: u64) -> anyhow::Result<()> {
        // Another pause may have begun in the meantime.
        let current = self.resuming.take_if(|resuming| resuming.number == number);
        let Some(resuming) = current else {
            return Ok(());
        };
        let response = self.execute(Command::Resume, Response::Done)?;
        for sender in resuming.senders {
            let _ = sender.send(response.clone());
        }
        Ok(())
    }

    fn on_clipboard_change(&mut self, change: ClipboardChange) -> anyhow::Result<()> {
        let sensitivity = change.sensitivity;
        let input = match change.image {
            None => Input::ClipboardChanged {
                text: change.text,
                sensitivity,
            },
            Some(CopiedImage::Read { image, fingerprint }) => {
                let image = self.images.known(image, fingerprint, &self.engine);
                Input::ImageCopied { image, sensitivity }
            }
            Some(CopiedImage::TooLarge) => Input::LargeImageCopied { sensitivity },
        };
        let actions = self.engine.handle(input);
        self.perform(actions)
    }

    /// Does what the engine asks for, in order. Failing to save the state is
    /// fatal: going on could reuse timestamps after a restart.
    fn perform(&mut self, actions: Vec<Action>) -> anyhow::Result<()> {
        self.update_peers();
        for action in actions {
            match action {
                Action::SaveState => {
                    self.data_dir.save_state(&self.engine.persistent_state())?;
                }
                Action::WriteClipboard(text) => {
                    tracing::debug!(?text, "writing to the clipboard");
                    if let Err(error) = self.clipboard.write(&text) {
                        tracing::warn!("{error}");
                    }
                }
                Action::WriteImage(image) => {
                    let hash = image.hash();
                    tracing::debug!(?hash, "writing an image to the clipboard");
                    let to_self = self.to_self.clone();
                    let written = Box::new(move || {
                        let _ = to_self.send(FromClipboard::ImageWritten(hash));
                    });
                    if let Err(error) = self.clipboard.write_image_then(&image, written) {
                        tracing::warn!("{error}");
                    }
                }
                Action::FetchImage {
                    id,
                    from,
                    hash,
                    info,
                } => {
                    let progress = Progress::default();
                    let data = self.network.fetch_image(from, hash, info.bytes, &progress);
                    self.images.fetch(id, hash, info, data, progress);
                }
                Action::CancelFetch { id } => self.images.cancel(id),
                Action::Send { to, message } => {
                    for peer in to {
                        self.network.send(peer, message.clone());
                    }
                }
                Action::SendV2 { to, message } => {
                    for peer in to {
                        self.network.send_v2(peer, message.clone());
                    }
                }
                Action::Disconnect { peer, reason } => self.network.disconnect(peer, reason),
                Action::Event(event) => self.on_event(&event),
            }
        }
        if let Some(offer) = self.images.changed(&self.engine) {
            self.network.offer_images(offer);
        }
        Ok(())
    }

    fn update_peers(&mut self) {
        let peers = Peers {
            devices: self.engine.peer_addrs(),
            accept_incoming: self.engine.status() == GroupStatus::Member,
        };
        if peers != self.peers {
            self.network.set_peers(&peers);
            self.peers = peers;
        }
    }

    /// Carries out a command and returns `done` if that works.
    fn execute(&mut self, command: Command, done: Response) -> anyhow::Result<Response> {
        Ok(match self.engine.execute(command) {
            Ok(actions) => {
                self.perform(actions)?;
                done
            }
            Err(error) => Response::Failed(error.to_string()),
        })
    }

    fn status(&self) -> StatusReport {
        let status = self.clipboard.status();
        let clipboard = ClipboardReport {
            backend: status.name.to_owned(),
            degraded: match status.health {
                Health::Good => None,
                Health::Degraded(reason) => Some(reason),
            },
        };
        let mut status = report::status(&self.engine, Some(clipboard));
        status.peers.iter_mut().for_each(|peer| self.complete(peer));
        status.notifications = Some(report::notifications(self.notifier.status()));
        status.public_blocked = self.network.public_dns() == Some(false) || self.lacks_relay();
        status
    }

    /// Adds what the engine does not know about a member.
    fn complete(&self, peer: &mut PeerReport) {
        if peer.online == Some(true) {
            peer.path = self.network.path(peer.id).map(report::path);
        }
        peer.version_gap = self.versions.gap(peer.id);
    }

    /// Whether a relay should be connected but is not. It takes a moment after the start.
    fn lacks_relay(&self) -> bool {
        self.settings.relay != RelayChoice::Disabled
            && self.started.elapsed() >= RELAY_PATIENCE
            && !self
                .network
                .relays()
                .iter()
                .any(|(_, connected)| *connected)
    }

    fn diagnosis(&self) -> Diagnosis {
        let relays = self.network.relays().into_iter();
        Diagnosis {
            version: rclinc_client::VERSION.to_owned(),
            program: self.program.clone(),
            status: self.status(),
            addresses: self.network.addresses(),
            mdns: self.settings.mdns,
            dns: self.settings.dns,
            dns_reached: self.network.public_dns(),
            relay: self.settings.relay != RelayChoice::Disabled,
            relays: relays
                .map(|(url, connected)| RelayReport { url, connected })
                .collect(),
            extension: self.clipboard.status().extension.map(report::extension),
            counter: self.engine.persistent_state().counter,
        }
    }

    fn send_thumbnail(&self, selection: &Selection, sender: oneshot::Sender<Response>) {
        let response = match self.engine.find(selection) {
            Ok(item) => match self.engine.stored_image(item.hash) {
                Some(image) => return self.images.thumbnail(image, sender),
                None => Response::Thumbnail(None),
            },
            Err(error) => Response::Failed(error.to_string()),
        };
        let _ = sender.send(response);
    }

    /// What to answer once this has been copied again.
    fn copied(&self, selection: &Selection) -> Response {
        let Ok(item) = self.engine.find(selection) else {
            // Carrying it out says so.
            return Response::Done;
        };
        let (length, hash) = (report::length(item), item.hash.short());
        if item.as_image().is_none() || self.engine.stored_image(item.hash).is_some() {
            Response::Copied { length, hash }
        } else {
            Response::Fetching { length, hash }
        }
    }

    fn answer(&mut self, request: Request) -> anyhow::Result<Response> {
        Ok(match request {
            Request::Status => Response::Status(Box::new(self.status())),
            Request::Diagnose => Response::Diagnosis(Box::new(self.diagnosis())),
            Request::Peers => {
                let mut peers = report::peers(&self.engine);
                peers.iter_mut().for_each(|peer| self.complete(peer));
                Response::Peers(peers)
            }
            Request::Addresses => Response::Addresses {
                device: self.engine.id(),
                addresses: self.network.addresses(),
            },
            Request::Events => Response::Events(self.events.to_vec()),
            Request::History { show } => {
                Response::History(report::history(&self.engine, &self.images, show))
            }
            // The control channel knows more about it.
            Request::Subscribe { .. } => Response::Done,
            Request::TakeOverNotices { event } => self.take_over_notices(event),
            Request::JoinProblem => Response::JoinProblem(self.join_problem),
            Request::PairStart => self.start_sponsoring(),
            Request::PairStatus => Response::Pairing(self.pairing_report()),
            Request::PairStop => {
                self.network.close_pairing();
                self.sponsoring = None;
                Response::Done
            }
            Request::Command(command) => {
                let done = match &command {
                    Command::Copy(selection) => self.copied(selection),
                    _ => Response::Done,
                };
                if matches!(command, Command::Pause(_)) {
                    // Or a text that could not be written could still appear.
                    self.clipboard.settle(Box::new(|| {}));
                    let resuming = self.resuming.take();
                    for sender in resuming.into_iter().flat_map(|it| it.senders) {
                        let again = "synchronisation was paused again in the meantime";
                        let _ = sender.send(Response::Failed(again.to_owned()));
                    }
                }
                self.execute(command, done)?
            }
            request => answer_from_engine(&self.engine, &request),
        })
    }
}

/// What other devices are told about this program. Not the commit, which does not fit.
fn app_version() -> AppVersion {
    AppVersion::new(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

/// Milliseconds since 1970 according to the system clock.
pub(crate) fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}

/// Returns when a pause with a time limit is over, and never for any other.
async fn pause_over(pause: Option<Pause>) {
    let Some(until) = pause.and_then(|pause| pause.until) else {
        return std::future::pending().await;
    };
    loop {
        let left = Duration::from_millis(until.saturating_sub(now()));
        if left.is_zero() {
            return;
        }
        tokio::time::sleep(left.min(CLOCK_CHECK)).await;
    }
}

/// Returns at the given time, or never if there is none.
async fn reached(time: Option<std::time::Instant>) {
    match time {
        Some(time) => tokio::time::sleep_until(time.into()).await,
        None => std::future::pending().await,
    }
}

/// Answers requests that need nothing but the engine.
fn answer_from_engine(engine: &Engine, request: &Request) -> Response {
    match request {
        Request::Id => Response::Id(engine.id()),
        Request::Status => Response::Status(Box::new(report::status(engine, None))),
        Request::Peers => Response::Peers(report::peers(engine)),
        // The history lives in the daemon's memory.
        Request::History { .. }
        | Request::Thumbnail(_)
        | Request::Addresses
        | Request::Events
        | Request::Command(_)
        | Request::PairStart
        | Request::PairStatus
        | Request::PairStop
        | Request::PairJoin { .. }
        | Request::JoinProblem
        | Request::Stop
        | Request::Diagnose
        | Request::TakeOverNotices { .. }
        | Request::Subscribe { .. } => {
            Response::Failed("the daemon is not running; start it with `rclinc daemon`".to_owned())
        }
    }
}

/// Handles a request while no daemon is running, working on the files only.
pub(crate) fn answer_offline(data_dir: &DataDir, request: Request) -> anyhow::Result<Response> {
    let key = data_dir.load_or_create_key()?;
    let state = data_dir.load_state(&key)?;
    let mut engine = Engine::new(key, state).context("the state file is inconsistent")?;
    // Saved by whatever saves the state next.
    engine.handle(Input::TimeIs(now()));
    match request {
        Request::Status => {
            engine.set_direction(data_dir.load_config()?.sync.direction);
            Ok(answer_from_engine(&engine, &Request::Status))
        }
        Request::Command(Command::Push(_) | Command::Copy(_)) => {
            Ok(answer_from_engine(&engine, &Request::Events))
        }
        Request::Command(command) => Ok(match execute_offline(data_dir, &mut engine, command)? {
            Ok(()) => Response::Done,
            Err(error) => Response::Failed(error.to_string()),
        }),
        request => Ok(answer_from_engine(&engine, &request)),
    }
}

fn execute_offline(
    data_dir: &DataDir,
    engine: &mut Engine,
    command: Command,
) -> anyhow::Result<Result<(), CommandError>> {
    let actions = match engine.execute(command) {
        Ok(actions) => actions,
        Err(error) => return Ok(Err(error)),
    };
    for action in actions {
        match action {
            Action::SaveState => data_dir.save_state(&engine.persistent_state())?,
            Action::Event(event) if event.severity() == Severity::Warning => {
                tracing::warn!("{event}");
            }
            // There are no connections and there is no clipboard; members learn
            // about the change when the daemon connects.
            _ => {}
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_devices_are_told_the_version() {
        assert_eq!(app_version().as_str(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn a_code_expires_unless_it_has_been_used() {
        let start = Instant::now();
        let mut sponsoring = Sponsoring {
            closes_at: start + PAIRING_WINDOW,
            outcome: None,
        };
        let last_moment = start + PAIRING_WINDOW - Duration::from_millis(1);
        assert_eq!(sponsoring.report(start), PairingReport::Waiting);
        assert_eq!(sponsoring.report(last_moment), PairingReport::Waiting);
        let end = start + PAIRING_WINDOW;
        assert_eq!(sponsoring.report(end), PairingReport::Expired);
        let failed = PairingReport::Failed("x".to_owned());
        sponsoring.outcome = Some(failed.clone());
        assert_eq!(sponsoring.report(end), failed);
    }
}
