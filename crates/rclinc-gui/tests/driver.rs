//! The driver with a background service that only writes down what it is asked, and with the
//! real one.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rclinc_client::{
    Client, ClientError, Connection, DeviceLabel, EventKind, LoggedEvent, MAX_REQUEST_BYTES,
    MAX_RESPONSE_BYTES, Request, Response, Topic,
};
use rclinc_clipboard::platform::{ControlListener, ControlStream};
use rclinc_core::{Command, DeviceName, Direction, Pause};
use rclinc_gui::{
    Driver, Inputs, Keeper, OpenAtLogin, Screen, Stage, build, channel, choose, knows_closing,
    name, open_at_login,
};
use rclinc_ui_model::{
    Action, Fields, Input, Language, Platform, Step, Surroundings, Tab, Tray, TrayItem, View,
    samples::{self, Samples},
};
use tauri::{App, test::MockRuntime, test::mock_builder};
use tempfile::TempDir;
use tokio::{
    runtime::Runtime,
    sync::{broadcast, watch},
    task::{JoinHandle, JoinSet},
    time::timeout,
};

/// Part of the made-up clipboard text.
const MARKER: &str = "RCLINC_TEST_MARKER_";

const PATIENCE: Duration = Duration::from_secs(30);

/// Remembers what the user would see.
#[derive(Default)]
struct Seen {
    view: watch::Sender<View>,
    tray: watch::Sender<Option<Tray>>,
    others: Mutex<Vec<String>>,
    notified: watch::Sender<Vec<String>>,
    /// Whether the system shows no notifications.
    is_mute: AtomicBool,
}

impl Stage for Seen {
    fn show(&self, view: View) {
        self.view.send_replace(view);
    }
    fn show_tray(&self, tray: Tray) {
        self.tray.send_replace(Some(tray));
    }
    fn open(&self) {
        self.others.lock().unwrap().push("open".to_owned());
    }
    fn hide(&self) {
        self.others.lock().unwrap().push("hide".to_owned());
    }
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        if self.is_mute.load(Ordering::Relaxed) {
            return Err("no".to_owned());
        }
        let text = format!("{title}: {body}");
        self.notified.send_modify(|notified| notified.push(text));
        Ok(())
    }
    fn quit(&self) {
        self.others.lock().unwrap().push("quit".to_owned());
    }
}

/// A data directory whose daemon uses neither the clipboard nor the network.
fn data_dir() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    let config = "# mine\n\
                  clipboard.backend = \"none\"\n\
                  notify.enabled = false\n\
                  discovery.dns = false\n\
                  discovery.mdns = false\n\
                  relay.mode = \"disabled\"\n\
                  network.bind = \"127.0.0.1:0\"\n";
    fs::write(directory.path().join("config.toml"), config).unwrap();
    fs::create_dir(directory.path().join("gui")).unwrap();
    directory
}

struct Interface {
    app: App<MockRuntime>,
    stage: Arc<Seen>,
    inputs: Inputs,
    driver: JoinHandle<()>,
}

impl Interface {
    fn start(data_dir: &Path, program: PathBuf, open_at_login: OpenAtLogin) -> Self {
        let (inputs, inbox) = channel();
        let app = build(
            mock_builder(),
            Arc::new(Screen::default()),
            inputs.clone(),
            None,
        );
        let stage = Arc::new(Seen::default());
        let surroundings = Surroundings {
            platform: Platform::Linux,
            language: Language::English,
            computer: "computer".to_owned(),
            version: "1.2.3".to_owned(),
            program: Some(program.display().to_string()),
            lasting: true,
            knows_closing: false,
            is_new: false,
        };
        let keeper = Keeper::new(data_dir, true, program, open_at_login);
        let driver = Driver::run(
            surroundings,
            Client::new(data_dir),
            Arc::new(keeper),
            stage.clone(),
            (inputs.clone(), inbox),
        );
        Self {
            app: app.unwrap(),
            stage,
            inputs,
            driver: tokio::spawn(driver),
        }
    }

    async fn tray(&self, matches: impl Fn(&Tray) -> bool) -> Tray {
        let mut tray = self.stage.tray.subscribe();
        let found = tray.wait_for(|tray| tray.as_ref().is_some_and(&matches));
        let found = timeout(PATIENCE, found).await;
        found
            .expect("the tray does not change")
            .unwrap()
            .clone()
            .unwrap()
    }

    /// Waits until the window shows this page.
    async fn page(&self, page: &str) -> View {
        let mut view = self.stage.view.subscribe();
        let found = timeout(PATIENCE, view.wait_for(|view| view.page == page)).await;
        match found {
            Ok(view) => view.unwrap().clone(),
            Err(_) => panic!("no page {page}: {:?}", self.stage.view.borrow()),
        }
    }

    /// Waits until this text is somewhere in the window.
    async fn shows(&self, text: &str) {
        let mut view = self.stage.view.subscribe();
        let shows = |view: &View| format!("{view:?}").contains(text);
        if timeout(PATIENCE, view.wait_for(shows)).await.is_err() {
            panic!("no {text}: {:?}", self.stage.view.borrow());
        }
    }

    fn act(&self, action: Action, fields: &[(&str, &str)]) {
        let fields = fields
            .iter()
            .map(|(id, text)| ((*id).into(), (*text).into()));
        self.inputs
            .send(Input::Act(action, fields.collect::<Fields>()));
    }

    /// Waits until there have been so many notifications.
    async fn notified(&self, count: usize) -> Vec<String> {
        let mut notified = self.stage.notified.subscribe();
        let enough = notified.wait_for(|notified| notified.len() >= count);
        timeout(PATIENCE, enough).await.unwrap().unwrap().clone()
    }

    fn others(&self) -> Vec<String> {
        self.stage.others.lock().unwrap().clone()
    }

    async fn quit(self) {
        self.act(Action::Quit, &[]);
        timeout(PATIENCE, self.driver).await.unwrap().unwrap();
        assert_eq!(self.stage.others.lock().unwrap().last().unwrap(), "quit");
    }
}

/// The command line of the same source, which has to be built before.
fn program() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let name = format!("rclinc{}", std::env::consts::EXE_SUFFIX);
    let program = root.join("target").join("debug").join(name);
    assert!(program.exists(), "run `cargo build -p rclinc-daemon` first");
    program
}

fn milliseconds() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    now.as_millis().try_into().unwrap()
}

fn never(_: bool) -> Result<(), String> {
    panic!("this test must not change that")
}

/// Answers like a background service that is fine, and writes down what it is asked.
struct Pretender {
    samples: Samples,
    /// Those that have happened so far.
    events: Mutex<Vec<LoggedEvent>>,
    /// What to tell those who are watching.
    news: broadcast::Sender<Topic>,
    asked: watch::Sender<Vec<Request>>,
}

impl Pretender {
    fn new() -> Arc<Self> {
        let samples = Samples {
            language: Language::English,
            platform: Platform::Linux,
            name: DeviceName::new("one").unwrap(),
            texts: vec![format!("{MARKER}copied")],
            reason: String::new(),
        };
        Arc::new(Self {
            samples,
            events: Mutex::default(),
            news: broadcast::Sender::new(16),
            asked: watch::Sender::default(),
        })
    }

    async fn start(self: &Arc<Self>, data_dir: &Path) -> JoinHandle<()> {
        let listener = ControlListener::bind(data_dir).await.unwrap();
        let service = Arc::clone(self);
        tokio::spawn(async move {
            // Ends the connections together with this.
            let mut connections = JoinSet::new();
            loop {
                let stream = listener.accept().await.unwrap();
                let service = Arc::clone(&service);
                connections.spawn(async move { service.answer(stream).await });
            }
        })
    }

    async fn answer(&self, stream: ControlStream) {
        let mut connection = Connection::accept(stream).await.unwrap();
        let request: Request = connection.receive(MAX_REQUEST_BYTES).await.unwrap();
        let mut news = self.news.subscribe();
        let events = self.events.lock().unwrap().clone();
        let response = match &request {
            Request::Subscribe { .. } => Response::Subscribed {
                events: events.len() as u64,
            },
            Request::Status => Response::Status(Box::new(self.samples.status())),
            Request::Peers => Response::Peers(self.samples.devices()),
            Request::History { show } => Response::History(self.samples.copies(*show)),
            Request::Events => Response::Events(events),
            Request::Command(_) | Request::TakeOverNotices { .. } => Response::Done,
            _ => Response::Failed("not here".to_owned()),
        };
        let is_watching = matches!(request, Request::Subscribe { notifies: true });
        self.asked.send_modify(|asked| asked.push(request));
        connection
            .send(&response, MAX_RESPONSE_BYTES)
            .await
            .unwrap();
        while is_watching && let Ok(topic) = news.recv().await {
            connection.send(&topic, 16).await.unwrap();
        }
    }

    /// Waits until it was asked for something.
    async fn is_asked(&self, matches: impl Fn(&Request) -> bool) -> Vec<Request> {
        let mut asked = self.asked.subscribe();
        let found = asked.wait_for(|asked| asked.iter().any(&matches));
        timeout(PATIENCE, found).await.unwrap().unwrap().clone()
    }

    fn happens(&self, kind: EventKind) {
        let mut events = self.events.lock().unwrap();
        let number = events.len() as u64;
        events.push(LoggedEvent {
            time: number,
            warning: false,
            text: String::new(),
            kind,
            number,
        });
        self.news.send(Topic::Events).unwrap();
    }
}

fn joined(number: u8) -> EventKind {
    let label = |number, name: &str| DeviceLabel {
        id: samples::device(number),
        name: Some(DeviceName::new(name).unwrap()),
    };
    EventKind::DeviceJoined {
        device: label(number, &format!("new {number}")),
        introducer: label(1, "one"),
        introducer_revoked: false,
    }
}

/// Every entry of the menu, through the same function that Tauri calls, down to what reaches
/// the background service.
#[tokio::test(flavor = "multi_thread")]
async fn every_entry_of_the_menu_does_what_it_says() {
    let directory = data_dir();
    let pretender = Pretender::new();
    let service = pretender.start(directory.path()).await;
    let interface = Interface::start(directory.path(), "no program".into(), never);
    let can_pause = |tray: &Tray| {
        let mut items = tray.items.iter();
        items.any(|item| item.action == Some(Action::Pause(None)))
    };
    let tray = interface.tray(can_pause).await;
    assert_eq!(tray.items.len(), 7);
    let actions: Vec<_> = tray.items.iter().map(|item| item.action.clone()).collect();
    // The state only tells something, and there is nothing to resume.
    assert_eq!(actions.iter().filter(|action| action.is_none()).count(), 2);

    let handle = interface.app.handle();
    let start = milliseconds();
    for item in &tray.items {
        choose(handle, &name(item.action.as_ref()));
    }
    // It is disabled as long as there is no pause.
    choose(handle, &name(Some(&Action::Resume)));
    let resume = Request::Command(Command::Resume);
    let asked = pretender.is_asked(|request| *request == resume).await;
    let pauses = asked.iter().filter_map(|request| match request {
        Request::Command(Command::Pause(Pause { until })) => Some(*until),
        _ => None,
    });
    let minutes = pauses.map(|until| until.map(|until| (until - start) / 60_000));
    assert_eq!(minutes.collect::<Vec<_>>(), [Some(5), Some(60), None]);

    // Opening the window needs no request, and quitting asks first.
    interface.page("Quitting").await;
    assert_eq!(interface.others(), ["open", "open"]);
    choose(handle, "nothing");
    choose(handle, "{\"Run\":\"something\"}");
    interface.quit().await;
    service.abort();
}

/// The interface tells about what happens while it is watching, and leaves the rest to the
/// background service.
#[tokio::test(flavor = "multi_thread")]
async fn invariant_s18_the_interface_notifies_once_and_without_clipboard_text() {
    let directory = data_dir();
    // The settings of the others turn them off. Here, nothing reaches the system either.
    fs::remove_file(directory.path().join("config.toml")).unwrap();
    let pretender = Pretender::new();
    // This one was before.
    let _early = pretender.news.subscribe();
    pretender.happens(joined(2));
    let service = pretender.start(directory.path()).await;
    let interface = Interface::start(directory.path(), "no program".into(), never);
    // The text is in the window, so it could be in a notification.
    interface.shows(MARKER).await;

    pretender.happens(joined(3));
    interface.notified(1).await;
    pretender.happens(joined(4));
    let notified = interface.notified(2).await;
    assert!(
        notified[0].contains("new 3") && notified[1].contains("new 4"),
        "{notified:?}"
    );
    assert!(!format!("{notified:?}").contains(MARKER));
    let asked = pretender.asked.borrow().clone();
    let is_taken_over = |request: &Request| matches!(request, Request::TakeOverNotices { .. });
    assert!(!asked.iter().any(is_taken_over));

    // If the system does not show it, the background service has to.
    interface.stage.is_mute.store(true, Ordering::Relaxed);
    pretender.happens(joined(5));
    let asked = pretender.is_asked(is_taken_over).await;
    let taken_over: Vec<_> = asked.iter().filter(|asked| is_taken_over(asked)).collect();
    assert_eq!(taken_over, [&Request::TakeOverNotices { event: 3 }]);
    // From now on, all of them.
    interface.stage.is_mute.store(false, Ordering::Relaxed);
    pretender.happens(joined(6));
    interface.act(Action::Go(Tab::Check), &[]);
    interface.shows("new 6").await;
    assert_eq!(interface.notified(2).await.len(), 2);
    interface.quit().await;
    service.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_is_shown_and_comes_back() {
    let directory = data_dir();
    let pretender = Pretender::new();
    let service = pretender.start(directory.path()).await;
    let interface = Interface::start(directory.path(), "no program".into(), never);
    let state = async |interface: &Interface, is_there: bool| {
        let can_pause = |item: &TrayItem| item.action == Some(Action::Pause(None));
        interface
            .tray(|tray| tray.items.iter().any(can_pause) == is_there)
            .await
    };
    let before = state(&interface, true).await;
    service.abort();
    let _ = service.await;
    let lost = state(&interface, false).await;
    assert_ne!(lost.items[0].label, before.items[0].label);
    let service = pretender.start(directory.path()).await;
    assert_eq!(state(&interface, true).await, before);
    interface.quit().await;
    service.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_window_only_hides_it_and_is_explained_once() {
    let directory = data_dir();
    let pretender = Pretender::new();
    let service = pretender.start(directory.path()).await;
    let gui = directory.path().join("gui");
    let interface = Interface::start(directory.path(), "no program".into(), never);
    interface.page("Recent").await;
    assert!(!knows_closing(&gui));
    interface.inputs.send(Input::Closed);
    interface.page("Closing").await;
    assert_eq!(interface.others(), [""; 0]);
    interface.act(Action::Dismiss, &[]);
    interface.page("Recent").await;
    assert_eq!(interface.others(), ["hide"]);
    assert!(knows_closing(&gui));
    interface.inputs.send(Input::Closed);
    interface.inputs.send(Input::Visited);
    eventually(async || interface.others() == ["hide", "hide", "open"]).await;
    interface.quit().await;
    service.abort();
}

/// Nobody else would end it, and it would keep the next one from starting.
#[test]
#[ignore = "needs `rclinc`, see scripts/check-gui.sh"]
fn the_interface_leaves_no_background_service_when_it_fails() {
    let directory = data_dir();
    let client = Client::new(directory.path());
    let failing = Runtime::new().unwrap();
    failing.block_on(async {
        let interface = Interface::start(directory.path(), program(), never);
        interface.page("SetupWelcome").await;
        client.id().await.unwrap();
    });
    drop(failing);
    let answer = Runtime::new().unwrap().block_on(client.id());
    assert!(answer.is_err(), "{answer:?}");
}

/// The first setup, a change that needs a restart, a check, and starting over, with a
/// background service that belongs to the interface.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs `rclinc`, see scripts/check-gui.sh"]
async fn the_interface_runs_a_background_service_of_its_own() {
    let directory = data_dir();
    let interface = Interface::start(directory.path(), program(), never);
    interface.page("SetupWelcome").await;
    let client = Client::new(directory.path());
    let id = client.id().await.unwrap();

    interface.act(Action::Setup(Step::Name), &[]);
    interface.act(Action::TakeName, &[("name", "own name")]);
    interface.page("SetupKind").await;
    interface.act(Action::Found, &[]);
    interface.page("Adding").await;
    interface.act(Action::EndAdding, &[]);
    interface.page("SetupLogin").await;
    interface.act(Action::PlanLogin(false), &[]);
    interface.act(Action::TakeLogin, &[]);
    interface.page("SetupDone").await;
    interface.act(Action::Finish, &[]);
    interface.page("Recent").await;
    assert_eq!(client.status().await.unwrap().name.as_str(), "own name");

    // The background service only looks at this when it starts.
    interface.act(Action::SetDirection(Direction::SendOnly), &[]);
    eventually(async || {
        let status = client.status().await;
        status.is_ok_and(|status| status.direction == Direction::SendOnly)
    })
    .await;
    let config = fs::read_to_string(directory.path().join("config.toml")).unwrap();
    assert!(
        config.starts_with("# mine\n") && config.contains("send-only"),
        "{config}"
    );
    interface.act(Action::Go(Tab::Devices), &[]);
    interface.shows("own name").await;

    interface.act(Action::Check, &[]);
    interface.page("Check").await;
    // The report is what `rclinc doctor --redact` prints.
    interface.shows("<address-1>").await;

    interface.act(Action::AskStartOver, &[]);
    interface.page("StartingOver").await;
    interface.act(Action::StartOver, &[]);
    interface.page("SetupWelcome").await;
    assert_ne!(client.id().await.unwrap(), id);

    interface.quit().await;
    // It has not left it behind.
    assert!(matches!(client.id().await, Err(ClientError::NotRunning)));
}

/// What the interface does if it cannot start the background service.
#[tokio::test(flavor = "multi_thread")]
async fn a_background_service_that_does_not_start_is_reported() {
    let directory = data_dir();
    let interface = Interface::start(directory.path(), "there is no such program".into(), never);
    interface.shows("there is no such program").await;
    interface.quit().await;
}

/// Whether the system would open the interface at the next login.
fn opens_at_login() -> bool {
    const NAME: &str = "io.github.vito-lin-dev.rclinc";
    if cfg!(windows) {
        let key = r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
        let query = std::process::Command::new("reg")
            .args(["query", key, "/v", NAME])
            .output();
        return query.unwrap().status.success();
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let file = match cfg!(target_os = "macos") {
        true => format!("Library/LaunchAgents/{NAME}.plist"),
        false => format!(".config/autostart/{NAME}.desktop"),
    };
    home.join(file).exists()
}

/// Turns the switch in the settings on and off on a computer without a user. Needs
/// RCLINC_REAL_SERVICE as well, like the test of the command line.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "changes what this computer starts at login"]
async fn the_switch_in_the_settings_changes_what_starts_at_login() {
    let is_allowed = std::env::var_os("RCLINC_REAL_SERVICE").is_some();
    assert!(
        is_allowed,
        "this replaces the service of whoever is logged in"
    );
    let directory = data_dir();
    let client = Client::new(directory.path());
    set_up(directory.path());
    let interface = Interface::start(directory.path(), program(), open_at_login);
    interface.page("Recent").await;
    interface.act(Action::Go(Tab::Settings), &[]);
    interface.shows("action: SetLogin(true)").await;

    interface.act(Action::SetLogin(true), &[]);
    let result = timeout(PATIENCE * 2, async {
        interface.shows("action: SetLogin(false)").await;
        client.id().await.is_ok() && opens_at_login()
    })
    .await;
    interface.act(Action::SetLogin(false), &[]);
    interface.shows("action: SetLogin(true)").await;
    assert_eq!(result, Ok(true));
    assert!(client.id().await.is_ok() && !opens_at_login());

    interface.quit().await;
    assert!(matches!(client.id().await, Err(ClientError::NotRunning)));
}

/// Lets the interface replace the service of a copy that was installed separately, on a
/// computer without a user, like the test above.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "changes what this computer starts at login"]
async fn the_switch_from_another_copy_keeps_this_device() {
    let is_allowed = std::env::var_os("RCLINC_REAL_SERVICE").is_some();
    assert!(
        is_allowed,
        "this replaces the service of whoever is logged in"
    );
    let directory = data_dir();
    let client = Client::new(directory.path());
    let elsewhere = tempfile::tempdir().unwrap();
    let copy = elsewhere.path().join(program().file_name().unwrap());
    fs::copy(program(), &copy).unwrap();
    if cfg!(windows) {
        let launcher = "rclinc-background.exe";
        let from = program().with_file_name(launcher);
        fs::copy(from, elsewhere.path().join(launcher)).unwrap();
    }
    set_up(directory.path());
    let config = fs::read_to_string(directory.path().join("config.toml")).unwrap();
    run(&copy, directory.path(), &["service", "install"]);
    let service = RealService(directory.path());

    let all = async {
        let before = client.status().await.unwrap();
        let runs = client.diagnose().await.unwrap().program.unwrap();
        assert_eq!(same(&runs), same(&copy));
        let interface = Interface::start(directory.path(), program(), never);
        interface.page("Recent").await;
        interface.act(Action::Go(Tab::Settings), &[]);
        interface.shows("action: AskReplace").await;
        interface.act(Action::AskReplace, &[]);
        interface.page("Replacing").await;
        interface.act(Action::Replace, &[]);
        interface.page("Settings").await;
        interface.shows("action: SetLogin(false)").await;

        // The same device with the same settings, but another program.
        let after = client.status().await.unwrap();
        assert_eq!((after.id, after.group), (before.id, before.group));
        assert_eq!((after.name, after.members), (before.name, before.members));
        let runs = client.diagnose().await.unwrap().program.unwrap();
        assert_eq!(same(&runs), same(program()));
        let status = run(
            &program(),
            directory.path(),
            &["service", "status", "--json"],
        );
        assert!(status.contains("\"starts_this_program\":true"), "{status}");
        let new = fs::read_to_string(directory.path().join("config.toml")).unwrap();
        assert_eq!(new, config);
        // The other copy is still there, and ending the interface ends nothing else.
        assert!(copy.exists());
        interface.quit().await;
        client.id().await.unwrap();
    };
    timeout(PATIENCE * 3, all).await.unwrap();
    drop(service);
    assert!(matches!(client.id().await, Err(ClientError::NotRunning)));
}

/// The service for a data directory. Leaves none behind, also if the test fails.
struct RealService<'a>(&'a Path);

impl Drop for RealService<'_> {
    fn drop(&mut self) {
        let mut command = std::process::Command::new(program());
        command.arg("--data-dir").arg(self.0);
        let output = command.args(["service", "uninstall"]).output();
        println!("{output:?}");
    }
}

/// The path without links in it.
fn same(path: impl AsRef<Path>) -> PathBuf {
    path.as_ref().canonicalize().unwrap()
}

/// Makes a group, so that the interface has nothing to ask at first.
fn set_up(data_dir: &Path) {
    run(&program(), data_dir, &["init", "--name", "own"]);
}

/// Runs a command that must succeed, and returns what it prints.
fn run(program: &Path, data_dir: &Path, arguments: &[&str]) -> String {
    let mut command = std::process::Command::new(program);
    command.arg("--data-dir").arg(data_dir).args(arguments);
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

async fn eventually(mut check: impl AsyncFnMut() -> bool) {
    let all = async {
        while !check().await {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(PATIENCE, all).await.expect("it does not happen");
}
