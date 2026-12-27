//! The driver with a background service that only writes down what it is asked, and with the
//! real one.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rclinc_client::{
    Client, ClientError, Connection, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response,
};
use rclinc_clipboard::platform::ControlListener;
use rclinc_core::{Command, DeviceName, Direction, Pause};
use rclinc_gui::{
    Driver, Inputs, Keeper, OpenAtLogin, Screen, Stage, build, channel, choose, name, open_at_login,
};
use rclinc_ui_model::{
    Action, Fields, Input, Language, Platform, Step, Surroundings, Tab, Tray, View,
    samples::Samples,
};
use tauri::{App, test::MockRuntime, test::mock_builder};
use tempfile::TempDir;
use tokio::{sync::watch, task::JoinHandle, time::timeout};

const PATIENCE: Duration = Duration::from_secs(30);

/// Remembers what the user would see.
#[derive(Default)]
struct Seen {
    view: watch::Sender<View>,
    tray: watch::Sender<Option<Tray>>,
    others: Mutex<Vec<String>>,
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
    fn notify(&self, _: &str, _: &str) -> Result<(), String> {
        Err("no".to_owned())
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

/// Answers like a background service that is fine, and passes on what it was asked.
async fn pretend(listener: ControlListener, asked: watch::Sender<Vec<Request>>, status: Response) {
    let mut watching = Vec::new();
    loop {
        let stream = listener.accept().await.unwrap();
        let mut connection = Connection::accept(stream).await.unwrap();
        let request = connection
            .receive::<Request>(MAX_REQUEST_BYTES)
            .await
            .unwrap();
        let response = match &request {
            Request::Subscribe { .. } => Response::Subscribed { events: 0 },
            Request::Status => status.clone(),
            Request::Peers => Response::Peers(Vec::new()),
            Request::History { .. } => Response::History(Vec::new()),
            Request::Events => Response::Events(Vec::new()),
            Request::Command(_) => Response::Done,
            _ => Response::Failed("not here".to_owned()),
        };
        connection
            .send(&response, MAX_RESPONSE_BYTES)
            .await
            .unwrap();
        if let Request::Subscribe { .. } = request {
            watching.push(connection);
        }
        asked.send_modify(|asked| asked.push(request));
    }
}

/// Every entry of the menu, through the same function that Tauri calls, down to what reaches
/// the background service.
#[tokio::test(flavor = "multi_thread")]
async fn every_entry_of_the_menu_does_what_it_says() {
    let directory = data_dir();
    let samples = Samples {
        language: Language::English,
        platform: Platform::Linux,
        name: DeviceName::new("one").unwrap(),
        texts: Vec::new(),
        reason: String::new(),
    };
    let listener = ControlListener::bind(directory.path()).await.unwrap();
    let asked = watch::Sender::new(Vec::new());
    let mut news = asked.subscribe();
    let status = Response::Status(Box::new(samples.status()));
    let service = tokio::spawn(pretend(listener, asked, status));

    let interface = Interface::start(directory.path(), "there is no such program".into(), never);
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
    let arrived = news.wait_for(|asked| asked.contains(&resume));
    let asked = timeout(PATIENCE, arrived).await.unwrap().unwrap().clone();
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

/// Makes a group, so that the interface has nothing to ask at first.
fn set_up(data_dir: &Path) {
    let mut command = std::process::Command::new(program());
    command
        .arg("--data-dir")
        .arg(data_dir)
        .args(["init", "--name", "own"]);
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

async fn eventually(mut check: impl AsyncFnMut() -> bool) {
    let all = async {
        while !check().await {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(PATIENCE, all).await.expect("it does not happen");
}
