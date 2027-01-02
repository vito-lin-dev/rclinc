//! The part of the app that runs as long as its process, whether or not there is a window.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use rclinc_client::Client;
use rclinc_core::v2::DeviceKind;
use rclinc_net::SystemNetwork;
use rclinc_shell::{DIRECTORY, Driver, Inputs, Screen, Stage, channel, updates};
use rclinc_ui_model::{
    Input, Language, LargeImages, Notice, Outcome, Platform, Question, Receipt, Surroundings, Tray,
    View, about_large_image, copied, receipt,
};
use rclinc_update::Checker;
use tokio::{
    runtime::{Builder, Runtime},
    sync::Notify,
};

use crate::{
    System,
    clipboard::Board,
    keeper::{Keeper, phone},
    log,
    send::{Parcel, is_new, refusal, send},
    words::Words,
};
#[cfg(debug_assertions)]
use crate::{
    page::finish,
    trial::{self, Hands, Trial},
};

/// What the app has to know about the phone.
#[derive(Debug, Clone)]
pub struct About {
    /// Where the key, the state and the settings are.
    pub data_dir: PathBuf,
    /// The name of the phone, as a proposal.
    pub device: String,
    /// The language of the system, such as `zh-Hant-TW`.
    pub locale: String,
    /// Whether it is a tablet.
    pub is_tablet: bool,
}

/// The node, the model and the connection between them.
pub struct App {
    /// What the page shows. It can come and go.
    pub screen: Arc<Screen>,
    /// What the user does goes there.
    pub inputs: Inputs,
    client: Client,
    watched: Arc<AtomicBool>,
    changes: Arc<Notify>,
    board: Arc<Board>,
    words: Words,
    /// Everything runs in here. Ends together with this.
    runtime: Runtime,
}

impl App {
    /// Starts everything. The node only starts if this device has been set up, or else as soon as
    /// the user has read the first page.
    pub fn start(about: About, system: Arc<dyn System>, checker: Checker) -> anyhow::Result<Self> {
        log::start(system.clone());
        // The driver writes there before the node has created it.
        let directory = about.data_dir.join(DIRECTORY);
        std::fs::create_dir_all(&directory)?;
        let runtime = Builder::new_multi_thread()
            // A phone has many processors, but each thread costs memory.
            .worker_threads(2)
            .enable_all()
            .build()?;
        let kind = match about.is_tablet {
            true => DeviceKind::Tablet,
            false => DeviceKind::Phone,
        };
        let language = Language::of_system(&about.locale);
        // The tests look for this.
        tracing::info!("starts as a {kind:?}");
        let words = Words::new(about.data_dir.clone(), language);
        let board = Board::new(
            system.clone(),
            words.clone(),
            directory.join("background.json"),
        );
        let board = Arc::new(board);
        let surroundings = Surroundings {
            platform: Platform::Android,
            language,
            computer: about.device,
            version: rclinc_client::VERSION.to_owned(),
            program: None,
            lasting: true,
            is_open: true,
            knows_closing: true,
            is_new: is_new(&about.data_dir),
            in_image: false,
            needs_extension: false,
            updates: updates(&directory),
        };
        let network = SystemNetwork::default();
        let keeper = Keeper::new(
            &about.data_dir,
            kind,
            system.clone(),
            network.clone(),
            board.clone(),
        );
        let keeper = Arc::new(keeper);
        let screen = Arc::new(Screen::default());
        let watched = Arc::<AtomicBool>::default();
        let changes = Arc::<Notify>::default();
        // The first look is before the node starts.
        changes.notify_one();
        let stage = PhoneStage {
            screen: screen.clone(),
            system: system.clone(),
            watched: watched.clone(),
            board: board.clone(),
            notice: Mutex::default(),
        };
        let (inputs, inbox) = channel();
        let connection = (inputs.clone(), inbox);
        let client = keeper.client();
        runtime.spawn(follow(
            system,
            board.clone(),
            changes.clone(),
            network,
            inputs.clone(),
        ));
        let stage = Arc::new(stage);
        runtime.spawn(Driver::run(
            surroundings,
            client.clone(),
            keeper,
            stage,
            checker,
            connection,
        ));
        Ok(Self {
            screen,
            inputs,
            client,
            watched,
            changes,
            board,
            words,
            runtime,
        })
    }

    /// Something about the phone may be different now: its network, what the user allows, or
    /// whether the app is in front.
    pub fn changed(&self) {
        self.changes.notify_one();
    }

    /// Asks the node, like the page does.
    pub fn client(&self) -> Client {
        self.client.clone()
    }

    /// Sends what the user has chosen in another app, and says what has become of it. Takes up to
    /// some seconds, and must not be called from within the app's own threads.
    pub fn send(&self, parcel: Parcel) -> Receipt {
        let time = parcel.copied;
        let outcome = self
            .runtime
            .block_on(send(&self.client, &self.board, parcel));
        match outcome {
            Outcome::Sent(_) | Outcome::Waiting if time.is_some() => {
                self.board.sent(time);
                self.changed();
            }
            // The first setup explains that this has not been forgotten.
            Outcome::NotSetUp => self.inputs.send(Input::Sent(outcome.clone())),
            _ => {}
        }
        receipt(self.words.language(), &outcome)
    }

    /// Why nothing like that can be sent now, if there is a reason. Asking this first saves
    /// reading and converting an image in vain.
    pub fn refusal(&self, is_private: bool) -> Option<Receipt> {
        let refusal = self.runtime.block_on(refusal(&self.client, is_private))?;
        if refusal == Outcome::NotSetUp {
            self.inputs.send(Input::Sent(refusal.clone()));
        }
        Some(receipt(self.words.language(), &refusal))
    }

    /// What the user wants to do with an image that is too large.
    pub fn large_images(&self) -> LargeImages {
        self.words.settings().large_images
    }

    /// What to ask about one.
    pub fn about_large_image(&self) -> Question {
        about_large_image(self.words.language())
    }

    /// Whether images wait until the user asks for them.
    pub fn saves_data(&self) -> bool {
        self.board.saves_data()
    }

    /// Puts what has arrived in the background into the clipboard, and says whether there was
    /// anything.
    pub fn copy_arrived(&self) -> Receipt {
        let written = self.board.write_waiting().unwrap_or_else(|problem| {
            tracing::warn!("cannot write to the clipboard: {problem}");
            false
        });
        if written {
            // The tests look for this.
            tracing::info!("what has arrived is in the clipboard");
        }
        copied(self.words.language(), written)
    }

    /// The language of the page.
    #[cfg(all(target_os = "android", debug_assertions))]
    pub(crate) fn language(&self) -> Language {
        self.words.language()
    }

    /// Carries out the trial with this name, which follows what the page shows.
    #[cfg(debug_assertions)]
    pub fn try_out(&self, name: String) -> Arc<Trial> {
        let trial = Arc::new(Trial::default());
        let hands = Hands {
            trial: trial.clone(),
            inputs: self.inputs.clone(),
            client: self.client(),
            system: self.board.system(),
        };
        self.watched.store(true, Ordering::Relaxed);
        let (_, view) = self.screen.present();
        self.screen.show(view, true);
        let handle = self.runtime.handle().clone();
        self.runtime.spawn_blocking(move || {
            let result = handle.block_on(trial::run(&name, hands));
            finish(result.map_err(|error| format!("{error:#}")));
        });
        trial
    }
}

/// Passes on what is new about the phone.
async fn follow(
    system: Arc<dyn System>,
    board: Arc<Board>,
    changes: Arc<Notify>,
    network: SystemNetwork,
    inputs: Inputs,
) {
    let mut before = (None, Default::default(), false);
    let mut shown = None;
    loop {
        // Several changes at once are one.
        changes.notified().await;
        let (system, seen) = (system.clone(), board.clone());
        let look = move || (system.facts(), phone(&*system, &seen), system.glance());
        let Ok((facts, phone, glance)) = tokio::task::spawn_blocking(look).await else {
            continue;
        };
        let now = (facts.network, phone.permits.clone(), glance.is_visible);
        board.set_metered(now.0.as_ref().is_some_and(|network| network.metered));
        // Whoever gets a permission may do more in the same network as well, and whoever comes
        // back to the app wants to see what is new at once.
        let (network_before, permits_before, was_visible) = &before;
        let is_back = now.2 && !was_visible;
        if (&now.0, &now.1) != (network_before, permits_before) || is_back {
            let nameservers = now.0.as_ref().map(|now| now.nameservers.clone());
            network.changed(nameservers.unwrap_or_default());
        }
        if shown.as_ref() != Some(&phone) {
            inputs.send(Input::Phone(phone.clone()));
            shown = Some(phone);
        }
        before = now;
    }
}

/// What the user can see.
struct PhoneStage {
    screen: Arc<Screen>,
    system: Arc<dyn System>,
    /// Whether a test wants to know what can be read on the page.
    watched: Arc<AtomicBool>,
    board: Arc<Board>,
    /// What is shown as long as the phone stays connected.
    notice: Mutex<Option<Notice>>,
}

impl Stage for PhoneStage {
    fn show(&self, view: View) {
        let report = self.watched.load(Ordering::Relaxed) && self.screen.present().1 != view;
        self.screen.show(view, report);
    }

    /// There is no icon with a menu, but perhaps a notification.
    fn show_tray(&self, tray: Tray) {
        self.board.set_pays(tray.fetch_on_metered);
        let mut notice = self.notice.lock().unwrap_or_else(PoisonError::into_inner);
        if *notice == tray.notice {
            return;
        }
        self.board.set_keeps(tray.notice.is_some());
        if let Err(problem) = self.system.keep(tray.notice.as_ref()) {
            tracing::warn!("Android does not keep the connection: {problem}");
        }
        *notice = tray.notice;
    }

    // The system decides about windows.
    fn open(&self) {}
    fn hide(&self) {}
    fn quit(&self) {}

    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        self.system.notify(title, body)
    }

    fn open_downloads(&self) -> Result<(), String> {
        self.system.open_downloads()
    }
}
