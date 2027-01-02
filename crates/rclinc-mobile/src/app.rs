//! The part of the app that runs as long as its process, whether or not there is a window.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rclinc_client::Client;
use rclinc_core::v2::DeviceKind;
use rclinc_net::SystemNetwork;
use rclinc_shell::{DIRECTORY, Driver, Inputs, Screen, Stage, channel, updates};
use rclinc_ui_model::{Input, Language, Platform, Surroundings, Tray, View};
use rclinc_update::Checker;
use tokio::{
    runtime::{Builder, Runtime},
    sync::Notify,
};

use crate::{Facts, System, keeper::Keeper, log};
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
        let surroundings = Surroundings {
            platform: Platform::Android,
            language: Language::of_system(&about.locale),
            computer: about.device,
            version: rclinc_client::VERSION.to_owned(),
            program: None,
            lasting: true,
            is_open: true,
            knows_closing: true,
            is_new: !["identity.key", "state"]
                .map(|file| about.data_dir.join(file).exists())
                .contains(&true),
            in_image: false,
            needs_extension: false,
            updates: updates(&directory),
        };
        let network = SystemNetwork::default();
        let keeper = Keeper::new(&about.data_dir, kind, system.clone(), network.clone());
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
        };
        let (inputs, inbox) = channel();
        let connection = (inputs.clone(), inbox);
        let client = keeper.client();
        runtime.spawn(follow(system, changes.clone(), network, inputs.clone()));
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

    /// Carries out the trial with this name, which follows what the page shows.
    #[cfg(debug_assertions)]
    pub fn try_out(&self, name: String) -> Arc<Trial> {
        let trial = Arc::new(Trial::default());
        let hands = Hands {
            trial: trial.clone(),
            inputs: self.inputs.clone(),
            client: self.client(),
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
    changes: Arc<Notify>,
    network: SystemNetwork,
    inputs: Inputs,
) {
    let mut before = Facts::default();
    loop {
        // Several changes at once are one.
        changes.notified().await;
        let system = system.clone();
        let Ok(facts) = tokio::task::spawn_blocking(move || system.facts()).await else {
            continue;
        };
        // Whoever gets the permission may do more in the same network as well.
        if (&facts.network, &facts.phone) != (&before.network, &before.phone) {
            let nameservers = facts.network.as_ref().map(|now| now.nameservers.clone());
            network.changed(nameservers.unwrap_or_default());
        }
        if facts.phone != before.phone {
            inputs.send(Input::Phone(facts.phone.clone()));
        }
        before = facts;
    }
}

/// What the user can see.
struct PhoneStage {
    screen: Arc<Screen>,
    system: Arc<dyn System>,
    /// Whether a test wants to know what can be read on the page.
    watched: Arc<AtomicBool>,
}

impl Stage for PhoneStage {
    fn show(&self, view: View) {
        let report = self.watched.load(Ordering::Relaxed) && self.screen.present().1 != view;
        self.screen.show(view, report);
    }

    // There is no icon with a menu, and the system decides about windows.
    fn show_tray(&self, _tray: Tray) {}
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
