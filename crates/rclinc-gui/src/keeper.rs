//! Runs the background service, either through the system or as a child of this program.
//!
//! Everything goes through the `rclinc` that belongs to this app, so that the command line
//! and the interface do the same.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::Arc,
    time::Duration,
};

use rclinc_client::Client;
use rclinc_clipboard::{platform, service::LOG_FILE};
use rclinc_shell::{Host, Inputs, Later};
use rclinc_ui_model::{CheckReport, Effect, Failure, Input, Owner, Seen, Trouble};
use serde::Deserialize;
use tokio::{sync::Mutex, time::Instant};

use crate::extension;

/// How long the background service may take to start or to end.
const PATIENCE: Duration = Duration::from_secs(20);

/// How often to look during that time.
const LOOK: Duration = Duration::from_millis(100);

/// Opens the interface at login, or not any more.
pub type OpenAtLogin = fn(bool) -> Result<(), String>;

/// Knows how to run the background service.
pub struct Keeper {
    client: Client,
    /// The `rclinc` that belongs to this app.
    program: PathBuf,
    /// Whether the data directory is another one than usual, so that `rclinc` has to be told.
    is_special: bool,
    open_at_login: OpenAtLogin,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The background service, if this program has started it.
    own: Option<Child>,
    /// What starts at login. Asked again after everything that may change it.
    service: Option<ServiceStatus>,
}

impl Drop for State {
    /// `Keeper::end` is the friendly way. This is for an interface that fails.
    fn drop(&mut self) {
        if let Some(child) = &mut self.own {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// What `rclinc service status --json` says.
#[derive(Deserialize)]
struct ServiceStatus {
    installed: bool,
    /// The program. Missing if the settings do not tell.
    starts: Option<String>,
    starts_this_program: Option<bool>,
}

/// What `rclinc doctor --json` says.
#[derive(Deserialize)]
struct Findings {
    checks: Vec<rclinc_ui_model::Check>,
}

impl Keeper {
    /// For the background service that uses `data_dir`.
    pub fn new(
        data_dir: &Path,
        is_special: bool,
        program: PathBuf,
        open_at_login: OpenAtLogin,
    ) -> Self {
        Self {
            client: Client::new(data_dir),
            program,
            is_special,
            open_at_login,
            state: Mutex::default(),
        }
    }

    /// How the background service is run at the moment.
    pub async fn seen(&self) -> Seen {
        let mut state = self.state.lock().await;
        if state.service.is_none() {
            state.service = self.service().await;
        }
        let own = state.is_running();
        let Some(service) = &state.service else {
            return Seen {
                own,
                ..Seen::default()
            };
        };
        Seen {
            installed: Some(service.installed),
            // Another path may lead to the same program.
            program: match service.starts_this_program {
                Some(true) => Some(self.program.display().to_string()),
                _ => service.starts.clone(),
            },
            own,
        }
    }

    /// Forgets what starts at login, in case somebody else has changed it.
    pub async fn look_again(&self) {
        self.state.lock().await.service = None;
    }

    /// Starts the background service.
    pub async fn start(&self, owner: Owner) -> Result<(), Failure> {
        let mut state = self.state.lock().await;
        let result = match owner {
            // Somebody may have removed the service in the meantime.
            Owner::System => {
                state.service = self.service().await;
                match state.service.as_ref().map(|service| service.installed) {
                    Some(false) => self.start_own(&mut state).await,
                    _ => self.succeed(&["service", "restart"]).await.map(drop),
                }
            }
            Owner::Interface | Owner::Other => self.start_own(&mut state).await,
        };
        result.map_err(|details| Failure {
            trouble: Trouble::ServiceFailed,
            details,
        })
    }

    /// Ends the background service and starts it again.
    pub async fn restart(&self, owner: Owner) -> Result<(), Failure> {
        if owner == Owner::Interface {
            self.end().await;
        }
        self.start(owner).await
    }

    /// Lets the system start the background service and the interface at login, or not any
    /// more. In both cases, the background service is running afterwards.
    pub async fn set_login(&self, on: bool) -> Result<(), Failure> {
        let mut state = self.state.lock().await;
        state.service = None;
        let result = if on {
            self.end_own(&mut state).await;
            let installed = self.succeed(&["service", "install"]).await;
            installed.and_then(|_| (self.open_at_login)(true))
        } else {
            let removed = self.succeed(&["service", "uninstall"]).await;
            (self.open_at_login)(false).and(removed.map(drop))
        };
        let running = self.keep_running(&mut state).await;
        result.and(running).map_err(|details| Failure {
            trouble: Trouble::LoginFailed,
            details,
        })
    }

    /// Lets the system start the background service of this app instead of another copy. The
    /// data directory stays the same, and with it the key, the settings and the devices.
    pub async fn replace(&self) -> Result<(), Failure> {
        let mut state = self.state.lock().await;
        state.service = None;
        self.end_own(&mut state).await;
        let replaced = self.succeed(&["service", "install", "--replace"]).await;
        let running = self.keep_running(&mut state).await;
        replaced.and(running).map_err(|details| Failure {
            trouble: Trouble::ReplaceFailed,
            details,
        })
    }

    /// Makes this a new device, as `rclinc reset` does.
    pub async fn start_over(&self) -> Result<(), String> {
        let mut state = self.state.lock().await;
        self.end_own(&mut state).await;
        let result = self.succeed(&["reset", "--yes"]).await;
        let running = self.keep_running(&mut state).await;
        result.and(running)
    }

    /// Looks for problems.
    pub async fn check(&self) -> Result<CheckReport, String> {
        // It fails if it has found something, and prints its findings nevertheless.
        let findings = self.run(&["doctor", "--json"]);
        let redacted = self.run(&["doctor", "--redact"]);
        let (findings, redacted) = tokio::join!(findings, redacted);
        let (findings, redacted) = (findings?, redacted?);
        let checks: Findings = serde_json::from_slice(&findings.stdout)
            .map_err(|error| format!("{error}\n{}", said(&findings)))?;
        Ok(CheckReport {
            checks: checks.checks,
            redacted: String::from_utf8_lossy(&redacted.stdout).into_owned(),
        })
    }

    /// Ends the background service if this program has started it.
    pub async fn end(&self) {
        self.end_own(&mut *self.state.lock().await).await;
    }

    async fn service(&self) -> Option<ServiceStatus> {
        let output = self.succeed(&["service", "status", "--json"]).await.ok()?;
        serde_json::from_str(&output).ok()
    }

    /// Starts the background service if nobody else does.
    async fn keep_running(&self, state: &mut State) -> Result<(), String> {
        let service = self.service().await;
        if service.is_some_and(|service| service.installed) || self.client.id().await.is_ok() {
            return Ok(());
        }
        self.start_own(state).await
    }

    /// Starts the background service as a child, and waits until it answers.
    async fn start_own(&self, state: &mut State) -> Result<(), String> {
        self.end_own(state).await;
        let log = self.client.data_dir().join(LOG_FILE);
        let start = || -> io::Result<Child> {
            fs::create_dir_all(self.client.data_dir())?;
            // The background service keeps it small.
            let log = File::options().create(true).append(true).open(&log)?;
            let mut command = self.command(&["daemon"]);
            command.stdout(Stdio::null()).stderr(log).spawn()
        };
        let child = start().map_err(|error| self.not_started(&error))?;
        let child = state.own.insert(child);
        let end = Instant::now() + PATIENCE;
        while self.client.id().await.is_err() {
            if let Ok(Some(status)) = child.try_wait() {
                state.own = None;
                return Err(format!("{status}, see {}", log.display()));
            }
            if Instant::now() > end {
                return Err(format!("no answer, see {}", log.display()));
            }
            tokio::time::sleep(LOOK).await;
        }
        Ok(())
    }

    async fn end_own(&self, state: &mut State) {
        let Some(mut child) = state.own.take() else {
            return;
        };
        // It removes its files and says goodbye. If it cannot, it has to go nevertheless.
        let _ = self.client.stop().await;
        let end = Instant::now() + PATIENCE;
        while matches!(child.try_wait(), Ok(None)) {
            if Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            tokio::time::sleep(LOOK).await;
        }
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        if self.is_special {
            command.arg("--data-dir").arg(self.client.data_dir());
        }
        command.args(arguments).stdin(Stdio::null());
        platform::without_window(&mut command);
        command
    }

    /// Runs `rclinc` and waits for its end.
    async fn run(&self, arguments: &[&str]) -> Result<Output, String> {
        let mut command = tokio::process::Command::from(self.command(arguments));
        command
            .output()
            .await
            .map_err(|error| self.not_started(&error))
    }

    /// Runs `rclinc` and returns what it prints, or what it complains about.
    async fn succeed(&self, arguments: &[&str]) -> Result<String, String> {
        let output = self.run(arguments).await?;
        match output.status.success() {
            true => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            false => Err(said(&output)),
        }
    }

    fn not_started(&self, error: &io::Error) -> String {
        format!("{}: {error}", self.program.display())
    }
}

impl Host for Keeper {
    fn seen(&self) -> Later<'_, Seen> {
        Box::pin(Self::seen(self))
    }

    fn look_again(&self) -> Later<'_, ()> {
        Box::pin(Self::look_again(self))
    }

    fn carry_out(self: Arc<Self>, effect: Effect, inputs: Inputs) {
        inputs.clone().send_later(async move {
            match effect {
                Effect::Start(owner) => Input::Started(self.start(owner).await),
                Effect::Restart(owner) => Input::Started(self.restart(owner).await),
                Effect::SetLogin(on) => Input::LoginChanged(self.set_login(on).await),
                Effect::Replace => Input::Replaced(self.replace().await),
                Effect::Check => Input::Checked(self.check().await),
                Effect::StartOver => Input::StartedOver(self.start_over().await),
                Effect::RemoveExtension => look_after(extension::remove_old(), &inputs).await,
                Effect::EnableExtension => look_after(extension::enable(), &inputs).await,
                Effect::LogOut => extension::log_out().await,
                // That is all there is.
                _ => extension::look().await,
            }
        });
    }

    fn end(&self) -> Later<'_, ()> {
        Box::pin(Self::end(self))
    }
}

/// Afterwards, the model first hears how things are now, and then whether it has worked.
async fn look_after(work: impl Future<Output = Input>, inputs: &Inputs) -> Input {
    let result = work.await;
    inputs.send(extension::look().await);
    result
}

impl State {
    fn is_running(&mut self) -> bool {
        let own = self.own.as_mut();
        own.is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }
}

/// What a command that has failed has to say about it.
fn said(output: &Output) -> String {
    let errors = String::from_utf8_lossy(&output.stderr);
    match errors.trim() {
        "" => output.status.to_string(),
        errors => errors.to_owned(),
    }
}
