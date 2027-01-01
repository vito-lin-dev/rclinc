//! Carries out what the model wants and tells it what has come of it.

use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rclinc_client::{CONTROL_VERSION, Client, ClientError, ConnectionError, Request, Response};
use rclinc_clipboard::platform;
use rclinc_ui_model::{
    Change, Effect, Input, Loss, Model, Purpose, Settings, Surroundings, Tray, Updates, View,
};
use rclinc_update::Checker;
use tokio::{
    sync::mpsc,
    task::JoinHandle,
    time::{MissedTickBehavior, interval, sleep},
};

use crate::{extension, keeper::Keeper};

/// Between two attempts to connect.
const PAUSE: Duration = Duration::from_secs(1);

/// Exists once the user knows that closing the window does not end the program.
const KNOWS_CLOSING: &str = "knows-closing";

/// What is known about new versions. Times and version numbers, nothing else (S21).
const UPDATES: &str = "updates.json";

const CONFIG_FILE: &str = "config.toml";

/// What the user can see. The real one has a window.
pub trait Stage: Send + Sync + 'static {
    /// Changes what is in the window.
    fn show(&self, view: View);
    /// Changes the icon in the menu bar or taskbar and its menu.
    fn show_tray(&self, tray: Tray);
    /// Brings the window to the front.
    fn open(&self);
    /// Hides the window.
    fn hide(&self);
    /// Shows a notification. May take a while.
    fn notify(&self, title: &str, body: &str) -> Result<(), String>;
    /// Shows the download page in the browser. May take a moment.
    fn open_downloads(&self) -> Result<(), String>;
    /// Ends the program.
    fn quit(&self);
}

/// Something for the model.
enum Message {
    Input(Input),
    /// From the attempt to connect with this number. Only the last one counts.
    Connection(u64, Input),
}

/// Where things for the model go.
#[derive(Clone)]
pub struct Inputs(mpsc::UnboundedSender<Message>);

impl Inputs {
    /// Tells the model that something has happened.
    pub fn send(&self, input: Input) {
        // Without a receiver, the program is ending.
        let _ = self.0.send(Message::Input(input));
    }
}

/// The other end of [`Inputs`].
pub struct Inbox(mpsc::UnboundedReceiver<Message>);

impl Inbox {
    /// Waits for anything, for a window that needs no [`Driver`].
    pub(crate) async fn next(&mut self) {
        self.0.recv().await;
    }
}

/// Connects those who know what happens with the driver.
pub fn channel() -> (Inputs, Inbox) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (Inputs(sender), Inbox(receiver))
}

/// Whether the user has been told what closing the window means. `directory` is that of the
/// interface.
pub fn knows_closing(directory: &Path) -> bool {
    directory.join(KNOWS_CLOSING).exists()
}

/// What was known about new versions the last time. `directory` is that of the interface.
pub fn updates(directory: &Path) -> Updates {
    // Without it, or if somebody has damaged it, the next answer brings it back.
    let text = fs::read_to_string(directory.join(UPDATES)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

fn remember_updates(directory: &Path, updates: &Updates) -> io::Result<()> {
    write(&directory.join(UPDATES), &serde_json::to_string(updates)?)
}

/// Keeps the model, the background service and the window together.
pub struct Driver {
    client: Client,
    keeper: Arc<Keeper>,
    stage: Arc<dyn Stage>,
    checker: Checker,
    inputs: Inputs,
    /// Requests that are asked one after the other.
    questions: mpsc::UnboundedSender<(Purpose, Request)>,
    connection: Option<JoinHandle<()>>,
    /// The number of the last attempt to connect.
    attempt: u64,
}

impl Driver {
    /// Runs until the user quits.
    pub async fn run(
        surroundings: Surroundings,
        client: Client,
        keeper: Arc<Keeper>,
        stage: Arc<dyn Stage>,
        checker: Checker,
        (inputs, mut inbox): (Inputs, Inbox),
    ) {
        let (questions, asked) = mpsc::unbounded_channel();
        tokio::spawn(answer(client.clone(), asked, inputs.clone()));
        let settings = read_settings(client.data_dir());
        let (mut model, mut effects) = Model::start(surroundings, settings);
        let mut driver = Self {
            client,
            keeper,
            stage,
            checker,
            inputs,
            questions,
            connection: None,
            attempt: 0,
        };
        let mut ticks = interval(Duration::from_secs(1));
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            for effect in effects.drain(..) {
                if effect == Effect::Quit {
                    driver.quit().await;
                    return;
                }
                driver.carry_out(effect);
            }
            driver.stage.show(model.view(now()));
            driver.stage.show_tray(model.tray(now()));
            let message = tokio::select! {
                message = inbox.0.recv() => message,
                _ = ticks.tick() => Some(Message::Input(Input::Tick)),
            };
            match message {
                Some(Message::Connection(attempt, _)) if attempt != driver.attempt => {}
                Some(Message::Input(input) | Message::Connection(_, input)) => {
                    effects = model.handle(input, now());
                }
                // It has a sender itself, so this does not happen.
                None => return,
            }
        }
    }

    async fn quit(&mut self) {
        if let Some(connection) = self.connection.take() {
            connection.abort();
        }
        self.keeper.end().await;
        self.stage.quit();
    }

    /// Never waits for anything that may take long.
    fn carry_out(&mut self, effect: Effect) {
        let keeper = Arc::clone(&self.keeper);
        let data_dir = self.client.data_dir();
        match effect {
            Effect::Connect { later } => self.connect(later),
            // Takes as long as the user needs to look for the other device.
            // And nobody should have to wait until a picture has been made.
            Effect::Ask(purpose @ (Purpose::Join | Purpose::Thumbnail(_)), request) => {
                let client = self.client.clone();
                self.start(async move { ask(&client, purpose, &request).await });
            }
            Effect::Ask(purpose, request) => {
                let _ = self.questions.send((purpose, request));
            }
            Effect::Start(owner) => {
                self.start(async move { Input::Started(keeper.start(owner).await) });
            }
            Effect::Restart(owner) => {
                self.start(async move { Input::Started(keeper.restart(owner).await) });
            }
            Effect::SetLogin(on) => {
                self.start(async move { Input::LoginChanged(keeper.set_login(on).await) });
            }
            Effect::Replace => {
                self.start(async move { Input::Replaced(keeper.replace().await) });
            }
            Effect::Save(change) => {
                let result = save(data_dir, change);
                self.inputs.send(Input::Saved(change, result));
            }
            Effect::Check => self.start(async move { Input::Checked(keeper.check().await) }),
            Effect::LookAtExtension => self.start(extension::look()),
            Effect::RemoveExtension => self.change_extension(extension::remove_old()),
            Effect::EnableExtension => self.change_extension(extension::enable()),
            Effect::LogOut => self.start(extension::log_out()),
            Effect::StartOver => {
                self.start(async move { Input::StartedOver(keeper.start_over().await) });
            }
            Effect::Notify { title, body, event } => {
                let (stage, inputs) = (Arc::clone(&self.stage), self.inputs.clone());
                tokio::task::spawn_blocking(move || {
                    if stage.notify(&title, &body).is_err() {
                        inputs.send(Input::NoteFailed { event });
                    }
                });
            }
            Effect::LetNotify { event } => {
                let client = self.client.clone();
                // Without a connection, the background service does it anyway.
                tokio::spawn(async move { client.take_over_notices(event).await });
            }
            Effect::FindUpdate => {
                let checker = self.checker.clone();
                self.start(async move { Input::Newest(checker.newest().await) });
            }
            Effect::RememberUpdates(updates) => {
                // If that fails, GitHub is asked again after the next start.
                let _ = remember_updates(&data_dir.join(crate::DIRECTORY), &updates);
            }
            Effect::OpenDownloads => {
                let (stage, inputs) = (Arc::clone(&self.stage), self.inputs.clone());
                tokio::task::spawn_blocking(move || {
                    if let Err(reason) = stage.open_downloads() {
                        inputs.send(Input::NoBrowser(reason));
                    }
                });
            }
            Effect::ShowWindow => self.stage.open(),
            Effect::HideWindow => self.stage.hide(),
            Effect::RememberClosing => {
                // If that fails, the user reads it once more.
                let _ = fs::write(data_dir.join(crate::DIRECTORY).join(KNOWS_CLOSING), "");
            }
            Effect::Quit => {}
        }
    }

    fn start(&self, work: impl Future<Output = Input> + Send + 'static) {
        let inputs = self.inputs.clone();
        tokio::spawn(async move { inputs.send(work.await) });
    }

    /// Afterwards, the model first hears how things are now, and then whether it has worked.
    fn change_extension(&self, work: impl Future<Output = Input> + Send + 'static) {
        let inputs = self.inputs.clone();
        tokio::spawn(async move {
            let result = work.await;
            inputs.send(extension::look().await);
            inputs.send(result);
        });
    }

    /// Tries to connect, instead of what it did so far.
    fn connect(&mut self, later: bool) {
        if let Some(connection) = self.connection.take() {
            connection.abort();
        }
        self.attempt += 1;
        let attempt = self.attempt;
        let Inputs(sender) = self.inputs.clone();
        let send = move |input| {
            let _ = sender.send(Message::Connection(attempt, input));
        };
        let (client, keeper) = (self.client.clone(), Arc::clone(&self.keeper));
        self.connection = Some(tokio::spawn(async move {
            if later {
                sleep(PAUSE).await;
            }
            let loss = match client.subscribe(true).await {
                Ok(mut news) => {
                    let events = news.events();
                    // Somebody may have changed it to make this connection possible.
                    keeper.look_again().await;
                    let seen = keeper.seen().await;
                    send(Input::Connected { events, seen });
                    while let Ok(topic) = news.next().await {
                        send(Input::Changed(topic));
                    }
                    // It has ended or was too slow. The next attempt will tell.
                    Loss::NotRunning
                }
                Err(error) => loss(&error),
            };
            send(Input::NoConnection(loss, keeper.seen().await));
        }));
    }
}

/// The time since 1970.
fn now() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default()
}

/// Asks everything that comes in, one after the other.
async fn answer(
    client: Client,
    mut questions: mpsc::UnboundedReceiver<(Purpose, Request)>,
    inputs: Inputs,
) {
    while let Some((purpose, request)) = questions.recv().await {
        inputs.send(ask(&client, purpose, &request).await);
    }
}

async fn ask(client: &Client, purpose: Purpose, request: &Request) -> Input {
    let result = match client.request(request).await {
        Ok(Response::Failed(reason)) => Err(reason),
        Ok(response) => Ok(response),
        Err(error) => Err(explain(&error)),
    };
    Input::Answered(purpose, result)
}

fn loss(error: &ClientError) -> Loss {
    match error {
        ClientError::NotRunning => Loss::NotRunning,
        // One that does not even say which version it speaks is from before all versions.
        ClientError::Version(ConnectionError::Version { other }) => {
            match other.is_none_or(|other| other < CONTROL_VERSION) {
                true => Loss::Older,
                false => Loss::Newer,
            }
        }
        error => Loss::Other(explain(error)),
    }
}

/// An error and its reasons.
fn explain(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut reason = error.source();
    while let Some(error) = reason {
        text = format!("{text}: {error}");
        reason = error.source();
    }
    text
}

fn read_config(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result,
    }
}

fn read_settings(data_dir: &Path) -> Result<Settings, String> {
    let text = read_config(&data_dir.join(CONFIG_FILE)).map_err(|error| explain(&error))?;
    Settings::read(&text).map_err(|error| explain(&error))
}

/// Changes one setting. Returns all of them.
fn save(data_dir: &Path, change: Change) -> Result<Settings, String> {
    let path = data_dir.join(CONFIG_FILE);
    // If the file is a link, it stays one.
    let path = path.canonicalize().unwrap_or(path);
    let text = read_config(&path).map_err(|error| explain(&error))?;
    let text = Settings::change(&text, change).map_err(|error| explain(&error))?;
    let settings = Settings::read(&text).map_err(|error| explain(&error))?;
    write(&path, &text).map_err(|error| explain(&error))?;
    Ok(settings)
}

/// Replaces a file in one go, so that nobody ever sees half of it.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let directory = path.parent().unwrap_or(Path::new("."));
    let mut new = tempfile::Builder::new().make_in(directory, platform::create_private_file)?;
    new.write_all(text.as_bytes())?;
    new.as_file().sync_all()?;
    new.persist(path)?;
    platform::sync_directory(directory)
}
