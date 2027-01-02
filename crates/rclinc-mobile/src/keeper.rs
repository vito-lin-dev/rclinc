//! Runs the node inside this process (D86).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use anyhow::bail;
use rclinc_client::{Answer, Client, ClientError, LocalNode, Request};
use rclinc_clipboard::{BackendKind, ClipboardBackend, NoClipboard, OnChange, notify, platform};
use rclinc_core::v2::DeviceKind;
use rclinc_net::SystemNetwork;
use rclinc_node::{Config, DataDir, KeyGuard, KeyLost, Node, NodeSetup, Requests};
use rclinc_shell::{Host, Inputs, Later};
use rclinc_ui_model::{Clip, Effect, Failure, Input, Outcome, Phone, Seen, Trouble};

use crate::{
    System,
    check::check,
    clipboard::{Board, PhoneClipboard},
    send::send,
    system::Keystore,
};

/// Passes requests to whatever node is running at the moment.
#[derive(Debug, Default)]
struct Present(Mutex<Option<Requests>>);

impl Present {
    fn set(&self, requests: Option<Requests>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = requests;
    }

    fn get(&self) -> Option<Requests> {
        let present = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        present.clone()
    }
}

impl LocalNode for Present {
    fn ask(&self, request: Request) -> Answer<'_> {
        Box::pin(async move {
            let requests = self.get().ok_or(ClientError::NotRunning)?;
            LocalNode::ask(&requests, request).await
        })
    }
}

/// Knows how to run the node. There is never more than one.
pub(crate) struct Keeper {
    data_dir: PathBuf,
    kind: DeviceKind,
    system: Arc<dyn System>,
    guard: Arc<dyn KeyGuard>,
    board: Arc<Board>,
    /// What the system says about the network.
    network: SystemNetwork,
    present: Arc<Present>,
    node: tokio::sync::Mutex<Option<Node>>,
}

impl Keeper {
    pub(crate) fn new(
        data_dir: &Path,
        kind: DeviceKind,
        system: Arc<dyn System>,
        network: SystemNetwork,
        board: Arc<Board>,
    ) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            kind,
            guard: Arc::new(Keystore(system.clone())),
            system,
            board,
            network,
            present: Arc::default(),
            node: tokio::sync::Mutex::default(),
        }
    }

    /// Asks the node, also after it has been started again.
    pub(crate) fn client(&self) -> Client {
        Client::in_process(self.data_dir.clone(), self.present.clone())
    }

    /// Starts the node, instead of the one that is running.
    async fn start(&self) -> anyhow::Result<()> {
        let mut node = self.node.lock().await;
        self.stop(&mut node).await;
        let opened = DataDir::open_guarded_patiently(&self.data_dir, &self.guard);
        let Ok(data_dir) = opened.await? else {
            bail!("the data directory is still in use");
        };
        let config = data_dir.load_config()?;
        let report = Arc::new(Mutex::new(None));
        let setup = self.setup(data_dir, &config, report.clone())?;
        let started = node.insert(Node::start(setup).await?);
        self.present.set(Some(started.requests()));
        let report = report.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(report) = report {
            self.board.set_node(report, started.data_saver());
        }
        Ok(())
    }

    /// What the node needs. It puts into `report` whom to tell what was copied here.
    fn setup(
        &self,
        data_dir: DataDir,
        config: &Config,
        report: Arc<Mutex<Option<OnChange>>>,
    ) -> anyhow::Result<NodeSetup> {
        let clipboard: Box<dyn ClipboardBackend> = match config.clipboard.backend.0 {
            Some(BackendKind::None) => Box::new(NoClipboard),
            _ => Box::new(PhoneClipboard(self.board.clone())),
        };
        let mut network = config.network()?;
        network.system = Some(self.network.clone());
        Ok(NodeSetup {
            kind: self.kind,
            data_dir: Arc::new(data_dir),
            clipboard: Box::new(move |on_change| {
                *report.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_change);
                clipboard
            }),
            network,
            direction: config.sync.direction,
            images: config.sync.images,
            // The interface is always there and tells the user in the right language.
            notifier: notify::disabled(),
        })
    }

    /// How things are now. What the user decides comes later, through [`App::changed`].
    ///
    /// [`App::changed`]: crate::App::changed
    fn tell(&self, done: Result<(), String>) -> Input {
        if let Err(problem) = done {
            tracing::warn!("the system has not shown what it should: {problem}");
        }
        Input::Phone(phone(&*self.system, &self.board))
    }

    async fn stop(&self, node: &mut Option<Node>) {
        self.present.set(None);
        if let Some(node) = node.take()
            && let Err(problem) = node.stop().await
        {
            tracing::warn!("the node has not ended well: {problem:#}");
        }
    }

    /// Makes this a new device, like `rclinc reset`, and runs it. Only the settings stay.
    async fn start_over(&self) -> anyhow::Result<()> {
        let mut node = self.node.lock().await;
        self.stop(&mut node).await;
        let Ok(lock) = DataDir::open_unchecked_patiently(&self.data_dir).await? else {
            bail!("the data directory is still in use");
        };
        // The key goes first. If this is interrupted, no node starts with what is left (S23).
        for file in DataDir::identity_files(&self.data_dir)? {
            fs::remove_file(file)?;
            platform::sync_directory(&self.data_dir)?;
        }
        drop((lock, node));
        // The interface waits for the new device.
        self.start().await
    }
}

/// What the page has to know about the phone.
pub(crate) fn phone(system: &dyn System, board: &Board) -> Phone {
    Phone {
        clip: board.look(),
        ..system.facts().phone
    }
}

impl Host for Keeper {
    fn seen(&self) -> Later<'_, Seen> {
        // It ends with this process, and the system can neither install nor start it.
        let seen = Seen {
            installed: Some(false),
            program: None,
            own: true,
        };
        Box::pin(async { seen })
    }

    fn look_again(&self) -> Later<'_, ()> {
        Box::pin(async {})
    }

    fn carry_out(self: Arc<Self>, effect: Effect, inputs: Inputs) {
        let again = inputs.clone();
        inputs.send_later(async move {
            match effect {
                Effect::StartOver => {
                    let done = self.start_over().await;
                    Input::StartedOver(done.map_err(|error| format!("{error:#}")))
                }
                Effect::Check => {
                    let (client, behind) = (self.client(), self.board.behind());
                    Input::Checked(Ok(check(&client, &*self.system, behind).await))
                }
                Effect::SendClipboard if self.system.glance().clip == Some(Clip::Image) => {
                    self.tell(self.system.open_sender())
                }
                Effect::SendClipboard => Input::Sent(match self.system.read_clipboard() {
                    Err(problem) => Outcome::Failed(problem),
                    Ok(parcel) => {
                        let copied = parcel.copied;
                        let outcome = send(&self.client(), &self.board, parcel).await;
                        if matches!(outcome, Outcome::Sent(_) | Outcome::Waiting) {
                            self.board.sent(copied);
                            // The button goes.
                            again.send(self.tell(Ok(())));
                        }
                        outcome
                    }
                }),
                Effect::AskPermit(permit) => self.tell(self.system.ask(permit)),
                Effect::Scan { hint, cancel } => match self.system.scan(&hint, &cancel) {
                    Ok(()) => self.tell(Ok(())),
                    Err(problem) => Input::NotScanned(problem),
                },
                Effect::OpenSystem => self.tell(self.system.open_settings()),
                // Starting is all that is left of what a phone has.
                _ => Input::Started(self.start().await.map_err(|error| {
                    tracing::warn!("the node does not start: {error:#}");
                    Failure {
                        trouble: match error.downcast_ref::<KeyLost>() {
                            Some(_) => Trouble::KeyLost,
                            None => Trouble::ServiceFailed,
                        },
                        details: format!("{error:#}"),
                    }
                })),
            }
        });
    }

    fn end(&self) -> Later<'_, ()> {
        Box::pin(async { self.stop(&mut *self.node.lock().await).await })
    }
}
