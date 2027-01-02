//! The app without a window, with a stand-in for the phone.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use rclinc_client::{Client, ClientError};
use rclinc_mobile_lib::{
    About, App, Facts, System, Unreadable,
    scanner::{self, Picture},
};
use rclinc_shell::Screen;
use rclinc_ui_model::{Action, Block, Fields, Grant, Input, Permit, Phone, Squares, Step, View};
use rclinc_update::Checker;
use tokio::time::timeout;
use zeroize::Zeroizing;

/// Nothing leaves this computer, and nobody asks GitHub.
const SETTINGS: &str = "relay.mode = \"disabled\"\n\
                        [discovery]\nmdns = false\ndns = false\n\
                        [network]\nbind = \"127.0.0.1:0\"\n\
                        [gui]\ncheck_updates = false\n";

#[derive(Default)]
struct FakePhone {
    clipboard: Mutex<Vec<String>>,
    notices: Mutex<Vec<String>>,
    facts: Mutex<Facts>,
    asked: Mutex<Vec<Permit>>,
    has_lost_key: AtomicBool,
    scans: AtomicUsize,
}

impl System for FakePhone {
    fn write_text(&self, text: &str) -> Result<(), String> {
        self.clipboard.lock().unwrap().push(text.to_owned());
        Ok(())
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        self.notices
            .lock()
            .unwrap()
            .push(format!("{title}: {body}"));
        Ok(())
    }

    fn open_downloads(&self) -> Result<(), String> {
        Ok(())
    }

    fn log(&self, _line: &str) {}

    fn seal(&self, key: &[u8]) -> Result<Vec<u8>, String> {
        Ok(key.iter().map(|byte| !byte).collect())
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Unreadable> {
        match self.has_lost_key.load(Ordering::Relaxed) {
            true => Err(Unreadable::Lost("gone".to_owned())),
            false => Ok(sealed.iter().map(|byte| !byte).collect::<Vec<_>>().into()),
        }
    }

    fn facts(&self) -> Facts {
        self.facts.lock().unwrap().clone()
    }

    fn ask(&self, permit: Permit) -> Result<(), String> {
        self.asked.lock().unwrap().push(permit);
        Ok(())
    }

    fn scan(&self, _: &str, _: &str) -> Result<(), String> {
        self.scans.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn open_settings(&self) -> Result<(), String> {
        Ok(())
    }
}

fn start(directory: &Path, phone: &Arc<FakePhone>) -> App {
    fs::write(directory.join("config.toml"), SETTINGS).unwrap();
    let about = About {
        data_dir: directory.to_owned(),
        device: "Zenfone".to_owned(),
        locale: "en-US".to_owned(),
        is_tablet: false,
    };
    let nobody = Checker::at("http://127.0.0.1:1/", Duration::from_secs(1));
    App::start(about, phone.clone(), nobody).unwrap()
}

async fn page(screen: &Screen, name: &str) -> View {
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    let poll = async {
        loop {
            let (_, view) = screen.present();
            if view.page.contains(name) {
                return view;
            }
            interval.tick().await;
        }
    };
    let found = timeout(Duration::from_secs(30), poll).await;
    found.unwrap_or_else(|_| panic!("no {name}, but {:?}", screen.present().1))
}

#[track_caller]
fn eventually(condition: impl AsyncFn() -> bool) -> impl Future<Output = ()> {
    let caller = std::panic::Location::caller();
    async move { wait_for(condition, caller).await }
}

async fn wait_for(condition: impl AsyncFn() -> bool, caller: &std::panic::Location<'_>) {
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    let poll = async {
        while !condition().await {
            interval.tick().await;
        }
    };
    let result = timeout(Duration::from_secs(30), poll).await;
    assert!(result.is_ok(), "waited in vain at {caller}");
}

fn press(app: &App, action: Action) {
    app.inputs.send(Input::Act(action, Fields::new()));
}

#[test]
fn a_new_phone_shows_the_first_page_and_runs_its_own_node() {
    let directory = tempfile::tempdir().unwrap();
    let app = start(directory.path(), &Arc::default());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        page(&app.screen, "Welcome").await;
        press(&app, Action::Setup(Step::Name));
        page(&app.screen, "Name").await;
        let client = app.client();
        eventually(async || client.id().await.is_ok()).await;
        assert!(directory.path().join("identity.key").exists());
        // Only this process can ask it.
        let outside = Client::new(directory.path()).id().await;
        assert!(matches!(outside, Err(ClientError::NotRunning)));
    });
}

/// All that can be read on the page.
fn shown(app: &App) -> String {
    serde_json::to_string(&app.screen.present().1).unwrap()
}

#[test]
fn a_lost_key_is_explained_and_the_user_can_start_over() {
    let directory = tempfile::tempdir().unwrap();
    let phone = Arc::<FakePhone>::default();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let id = runtime.block_on(async {
        let app = start(directory.path(), &phone);
        press(&app, Action::Setup(Step::Name));
        let client = app.client();
        eventually(async || client.id().await.is_ok()).await;
        let id = client.id().await.unwrap();
        // The app must not end within a runtime.
        tokio::task::spawn_blocking(move || drop(app))
            .await
            .unwrap();
        id
    });

    phone.has_lost_key.store(true, Ordering::Relaxed);
    let app = start(directory.path(), &phone);
    runtime.block_on(async {
        eventually(async || shown(&app).contains("secret key of this device is lost")).await;
        // It is not replaced before the user wants that.
        assert!(directory.path().join("identity.key").exists());
        press(&app, Action::AskStartOver);
        page(&app.screen, "StartingOver").await;
        phone.has_lost_key.store(false, Ordering::Relaxed);
        press(&app, Action::StartOver);
        let client = app.client();
        eventually(async || client.id().await.is_ok_and(|new| new != id)).await;
    });
}

#[test]
fn what_the_user_allows_is_asked_for_and_followed() {
    let directory = tempfile::tempdir().unwrap();
    let phone = Arc::<FakePhone>::default();
    let allow = |grant| {
        let permits = [(Permit::LocalNetwork, grant)].into();
        phone.facts.lock().unwrap().phone = Phone { permits };
    };
    allow(Grant::Open);
    let app = start(directory.path(), &phone);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        press(&app, Action::Setup(Step::Name));
        let client = app.client();
        eventually(async || client.id().await.is_ok()).await;
        press(&app, Action::Setup(Step::Join));
        eventually(async || shown(&app).contains("may not talk to devices in your network yet"))
            .await;
        press(&app, Action::Allow(Permit::LocalNetwork));
        eventually(async || *phone.asked.lock().unwrap() == [Permit::LocalNetwork]).await;
        allow(Grant::Refused);
        app.changed();
        eventually(async || shown(&app).contains("Open the system settings")).await;
        allow(Grant::Given);
        app.changed();
        eventually(async || !shown(&app).contains("may not talk")).await;
    });
}

/// The camera is a stand-in. Everything else is as on a phone, with another node to join.
#[test]
fn whoever_scans_and_agrees_is_paired() {
    let (computer, directory) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let phone = Arc::<FakePhone>::default();
    let computer = start(computer.path(), &Arc::default());
    let app = start(directory.path(), &phone);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        for app in [&computer, &app] {
            press(app, Action::Setup(Step::Name));
            let client = app.client();
            eventually(async || client.id().await.is_ok()).await;
        }
        press(&computer, Action::Setup(Step::Kind));
        press(&computer, Action::Found);
        let client = computer.client();
        let status = async || client.status().await.unwrap();
        eventually(async || status().await.members == 1).await;
        press(&computer, Action::Add);
        eventually(async || squares(&computer).is_some()).await;
        let luma = picture(&squares(&computer).unwrap());
        let width = luma.len().isqrt();
        let scanned = scanner::read(Picture {
            luma: &luma,
            width,
            height: width,
            stride: width,
        });

        press(&app, Action::Setup(Step::Join));
        press(&app, Action::Scan);
        eventually(async || phone.scans.load(Ordering::Relaxed) == 1).await;
        app.inputs.send(Input::Scanned(scanned.unwrap()));
        page(&app.screen, "Accepting").await;
        assert_eq!(status().await.members, 1);
        press(&app, Action::Accept);
        page(&app.screen, "SetupDone").await;
        eventually(async || status().await.members == 2).await;
        // The code is used up, and the picture goes with it.
        eventually(async || squares(&computer).is_none()).await;
    });
}

fn squares(app: &App) -> Option<Squares> {
    let blocks = app.screen.present().1.blocks.into_iter();
    let mut found = blocks.filter_map(|block| match block {
        Block::Scan { squares, .. } => Some(squares),
        _ => None,
    });
    found.next()
}

/// What a camera sees in front of a screen.
fn picture(squares: &Squares) -> Vec<u8> {
    const DOTS: usize = 5;
    let side = (squares.size + 8) * DOTS;
    let dark = squares.dark.as_bytes();
    let at = |dot: usize| (dot / DOTS).checked_sub(4).filter(|it| *it < squares.size);
    let all = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
    all.map(|(x, y)| match at(x).zip(at(y)) {
        Some((x, y)) if dark[y * squares.size + x] == b'1' => 30,
        _ => 220,
    })
    .collect()
}
