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
use rclinc_core::{ClipText, Command, ImageData, v2::DeviceKind};
use rclinc_mobile_lib::{
    About, App, Facts, Glance, NetworkFacts, System, Unreadable,
    scanner::{self, Picture},
    send::{Content, Parcel},
};
use rclinc_shell::Screen;
use rclinc_ui_model::{
    Action, Block, Clip, Fields, Grant, Input, Notice, Permit, Phone, Squares, Step, View, samples,
};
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
    /// What the user has copied in another app, and how often this was read.
    copied: Mutex<Option<String>>,
    reads: AtomicUsize,
    kept: Mutex<Vec<Option<Notice>>>,
    is_behind: AtomicBool,
    images: Mutex<Vec<Vec<u8>>>,
    /// How often the small window was opened.
    senders: AtomicUsize,
    has_image: AtomicBool,
}

impl System for FakePhone {
    fn write_text(&self, text: &str, _mark: &str) -> Result<(), String> {
        self.clipboard.lock().unwrap().push(text.to_owned());
        *self.copied.lock().unwrap() = None;
        Ok(())
    }

    fn write_image(&self, png: &[u8], _mark: &str) -> Result<(), String> {
        self.images.lock().unwrap().push(png.to_owned());
        Ok(())
    }

    fn open_sender(&self) -> Result<(), String> {
        self.senders.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn glance(&self) -> Glance {
        let is_there = !self.is_behind.load(Ordering::Relaxed);
        let copied = self.copied.lock().unwrap().is_some();
        let has_image = self.has_image.load(Ordering::Relaxed);
        Glance {
            now: 1_000_000,
            is_visible: is_there,
            is_focused: is_there,
            clip: match (is_there, has_image) {
                (false, _) => None,
                (true, true) => Some(Clip::Image),
                (true, false) => copied.then_some(Clip::Sendable),
            },
            copied: (copied || has_image).then_some(1),
            mark: None,
        }
    }

    fn read_clipboard(&self) -> Result<Parcel, String> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        let text = self.copied.lock().unwrap().clone();
        Ok(Parcel {
            content: text.map_or(Content::Nothing, Content::Text),
            is_private: false,
            copied: Some(1),
        })
    }

    fn offer(&self, _: &Notice) -> Result<(), String> {
        Ok(())
    }

    fn withdraw(&self) {}

    fn keep(&self, notice: Option<&Notice>) -> Result<(), String> {
        self.kept.lock().unwrap().push(notice.cloned());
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
    start_as(directory, phone, false)
}

fn start_as(directory: &Path, phone: &Arc<FakePhone>, is_tablet: bool) -> App {
    fs::write(directory.join("config.toml"), SETTINGS).unwrap();
    let about = About {
        data_dir: directory.to_owned(),
        device: "Zenfone".to_owned(),
        locale: "en-US".to_owned(),
        is_tablet,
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
        phone.facts.lock().unwrap().phone = Phone {
            permits,
            ..Phone::default()
        };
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

/// Two phones, and the first one already belongs to a group of its own.
struct Two {
    computer: App,
    app: App,
    /// That of `app`.
    phone: Arc<FakePhone>,
    other: Arc<FakePhone>,
    runtime: tokio::runtime::Runtime,
    directory: tempfile::TempDir,
    _computer: tempfile::TempDir,
}

fn two() -> Two {
    let directories = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (phone, other) = (Arc::<FakePhone>::default(), Arc::<FakePhone>::default());
    let computer = start(directories.0.path(), &other);
    let app = start_as(directories.1.path(), &phone, true);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        for app in [&computer, &app] {
            press(app, Action::Setup(Step::Name));
            let client = app.client();
            eventually(async || client.id().await.is_ok()).await;
        }
        press(&computer, Action::Setup(Step::Kind));
        press(&computer, Action::Found);
        eventually(async || members(&computer).await == 1).await;
    });
    Two {
        computer,
        app,
        phone,
        other,
        runtime,
        directory: directories.1,
        _computer: directories.0,
    }
}

async fn members(app: &App) -> usize {
    app.client().status().await.unwrap().members
}

async fn online(app: &App) -> usize {
    app.client().status().await.unwrap().online
}

/// The camera is a stand-in. Everything else is as on a phone, with another node to join.
fn pair(two: &Two) {
    let Two {
        computer,
        app,
        phone,
        ..
    } = two;
    two.runtime.block_on(async {
        // The first device shows a code by itself. Asking for another one here would make this one
        // useless, perhaps just after it was read.
        eventually(async || squares(computer).is_some()).await;
        let luma = picture(&squares(computer).unwrap());
        let width = luma.len().isqrt();
        let scanned = scanner::read(Picture {
            luma: &luma,
            width,
            height: width,
            stride: width,
        });

        press(app, Action::Setup(Step::Join));
        press(app, Action::Scan);
        eventually(async || phone.scans.load(Ordering::Relaxed) == 1).await;
        app.inputs.send(Input::Scanned(scanned.unwrap()));
        page(&app.screen, "Accepting").await;
        assert_eq!(members(computer).await, 1);
        press(app, Action::Accept);
        page(&app.screen, "SetupDone").await;
        eventually(async || members(computer).await == 2).await;
        // The code is used up, and the picture goes with it.
        eventually(async || squares(computer).is_none()).await;
        press(app, Action::Finish);
        eventually(async || online(app).await == 1).await;
    });
}

#[test]
fn whoever_scans_and_agrees_is_paired() {
    pair(&two());
}

#[test]
fn others_see_whether_it_is_a_phone_or_a_tablet() {
    let two = two();
    pair(&two);
    let kinds = async |app: &App| {
        let status = app.client().status().await.unwrap();
        let others = status.peers.iter().filter(|peer| peer.online.is_some());
        others.map(|peer| peer.kind).collect::<Vec<_>>()
    };
    two.runtime.block_on(async {
        eventually(async || kinds(&two.computer).await == [DeviceKind::Tablet]).await;
        eventually(async || kinds(&two.app).await == [DeviceKind::Phone]).await;
    });
}

fn text(text: &str) -> Parcel {
    Parcel {
        content: Content::Text(text.to_owned()),
        is_private: false,
        copied: None,
    }
}

#[test]
fn what_is_shared_in_another_app_arrives() {
    let two = two();
    pair(&two);
    let receipt = two.app.send(text("from another app"));
    assert_eq!((&*receipt.title, receipt.open), ("Sent to 1 device.", None));
    two.runtime.block_on(async {
        let arrived = async || *two.other.clipboard.lock().unwrap() == ["from another app"];
        eventually(arrived).await;
    });
    // The clipboard of this phone is not touched.
    assert!(two.phone.clipboard.lock().unwrap().is_empty());
    let private = Parcel {
        is_private: true,
        ..text("secret")
    };
    let receipt = two.app.send(private);
    assert!(receipt.body.contains("private"), "{receipt:?}");
}

#[test]
fn a_phone_without_devices_leads_to_the_first_setup() {
    let directory = tempfile::tempdir().unwrap();
    let app = start(directory.path(), &Arc::default());
    let receipt = app.send(text("too early"));
    assert_eq!(receipt.open.as_deref(), Some("Set up rclinc"));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        eventually(async || shown(&app).contains("send it again")).await;
    });
    assert!(!shown(&app).contains("too early"));
}

#[test]
fn the_button_sends_the_clipboard_and_nothing_reads_it_before() {
    let two = two();
    pair(&two);
    *two.phone.copied.lock().unwrap() = Some("copied there".to_owned());
    two.app.changed();
    two.runtime.block_on(async {
        eventually(async || shown(&two.app).contains("Send clipboard")).await;
        assert_eq!(two.phone.reads.load(Ordering::Relaxed), 0);
        press(&two.app, Action::SendClipboard);
        let arrived = async || *two.other.clipboard.lock().unwrap() == ["copied there"];
        eventually(arrived).await;
        // It is there now, so the button has gone.
        eventually(async || !shown(&two.app).contains("Send clipboard")).await;
        eventually(async || shown(&two.app).contains("Sent to 1 device.")).await;
    });
    assert_eq!(two.phone.reads.load(Ordering::Relaxed), 1);
}

#[test]
fn what_arrives_in_the_background_waits_or_the_phone_stays_connected() {
    let two = two();
    pair(&two);
    let push = async |text: &str| {
        let text = ClipText::new(text.to_owned());
        two.computer
            .client()
            .execute(Command::Push(text))
            .await
            .unwrap();
        let client = two.app.client();
        let status = async || client.history(false).await.unwrap().len();
        let before = status().await;
        eventually(async || status().await > before || before > 0).await;
    };
    let written = || two.phone.clipboard.lock().unwrap().clone();
    two.runtime.block_on(async {
        two.phone.is_behind.store(true, Ordering::Relaxed);
        two.app.changed();
        push("first").await;
        assert!(written().is_empty());
        two.phone.is_behind.store(false, Ordering::Relaxed);
        two.app.changed();
        eventually(async || written() == ["first"]).await;

        assert!(two.phone.kept.lock().unwrap().is_empty());
        press(&two.app, Action::SetKeep(true));
        eventually(async || !two.phone.kept.lock().unwrap().is_empty()).await;
        two.phone.is_behind.store(true, Ordering::Relaxed);
        two.app.changed();
        push("second").await;
        eventually(async || written() == ["first", "second"]).await;
        press(&two.app, Action::SetKeep(false));
        eventually(async || two.phone.kept.lock().unwrap().last() == Some(&None)).await;
    });
    for notice in two.phone.kept.lock().unwrap().iter().flatten() {
        assert!(!format!("{notice:?}").contains("second"), "{notice:?}");
    }
    let settings = fs::read_to_string(two.directory.path().join("config.toml")).unwrap();
    assert!(settings.contains("keep_connected = false"), "{settings}");
}

fn image(png: &ImageData) -> Parcel {
    Parcel {
        content: Content::Image(png.as_bytes().to_owned()),
        ..text("")
    }
}

/// The bytes stay the same on the whole way, and so do the pixels.
#[test]
fn images_travel_in_both_directions() {
    let two = two();
    pair(&two);
    let png = samples::picture();
    let receipt = two.app.send(image(&png));
    assert_eq!(receipt.title, "Sent to 1 device.");
    let written = |phone: &FakePhone| phone.images.lock().unwrap().clone();
    let sent = png.as_bytes().to_owned();
    two.runtime.block_on(async {
        eventually(async || written(&two.other) == [sent.clone()]).await;
    });
    // What has come from another device and is sent again does not become a new item (S28).
    assert!(two.computer.send(image(&png)).body.is_empty());
    two.runtime.block_on(async {
        let push = Command::Push(ClipText::new("afterwards".to_owned()));
        two.computer.client().execute(push).await.unwrap();
        let client = two.app.client();
        eventually(async || client.history(false).await.unwrap().len() == 2).await;
    });
    assert!(written(&two.phone).is_empty());

    let broken = ImageData::new(vec![1, 2, 3]);
    let receipt = two.app.send(image(&broken));
    assert!(receipt.body.contains("texts and images"), "{receipt:?}");
}

#[test]
fn a_network_that_costs_money_gets_images_on_request() {
    let two = two();
    pair(&two);
    let network = |is_metered| {
        two.phone.facts.lock().unwrap().network = Some(NetworkFacts {
            kind: "cellular".to_owned(),
            metered: is_metered,
            ..NetworkFacts::default()
        });
        two.app.changed();
    };
    network(true);
    let written = || two.phone.images.lock().unwrap().len();
    two.runtime.block_on(async {
        // The app looks at the network within a moment. This text comes after that.
        eventually(async || two.app.saves_data()).await;
        // That one waits for an answer in a thread of its own.
        tokio::task::block_in_place(|| two.computer.send(image(&samples::picture())));
        eventually(async || shown(&two.app).contains("Tap to get it")).await;
        assert_eq!(written(), 0);
        let history = two.app.client().history(false).await.unwrap();
        press(&two.app, Action::Copy(history[0].hash.clone()));
        eventually(async || written() == 1).await;
    });
}

#[test]
fn an_image_is_sent_by_the_small_window() {
    let two = two();
    pair(&two);
    two.phone.has_image.store(true, Ordering::Relaxed);
    two.app.changed();
    two.runtime.block_on(async {
        eventually(async || shown(&two.app).contains("Send clipboard")).await;
        press(&two.app, Action::SendClipboard);
        eventually(async || two.phone.senders.load(Ordering::Relaxed) == 1).await;
    });
    assert_eq!(two.phone.reads.load(Ordering::Relaxed), 0);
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
