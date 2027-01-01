//! What the running GNOME Shell knows about the extension, and the session it belongs to.
//!
//! The interfaces are those that `gnome-extensions` and `gnome-session-quit` use, see
//! `data/dbus-interfaces/org.gnome.Shell.Extensions.xml` in GNOME Shell and
//! `gnome-session/org.gnome.SessionManager.xml` in gnome-session, both of version 46.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use tokio::time::{Instant, sleep, timeout};
use zbus::{Connection, OwnedVariant};

use super::{
    Condition,
    files::{Copies, Places, UUID},
};
use crate::gnome::{ExtensionProxy, compare, describe, extension_version};

/// How long GNOME Shell may take for anything.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// How often to look during that time.
const LOOK: Duration = Duration::from_millis(100);

#[zbus::proxy(
    interface = "org.gnome.Shell.Extensions",
    default_service = "org.gnome.Shell",
    default_path = "/org/gnome/Shell"
)]
trait Extensions {
    /// Empty if GNOME Shell did not find the extension at login.
    fn get_extension_info(&self, uuid: &str) -> zbus::Result<HashMap<String, OwnedVariant>>;

    /// What `gnome-extensions enable` calls. False if GNOME Shell does not know it.
    fn enable_extension(&self, uuid: &str) -> zbus::Result<bool>;

    /// The switch for all extensions that do not belong to the system.
    #[zbus(property(emits_changed_signal = "false"))]
    fn user_extensions_enabled(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn set_user_extensions_enabled(&self, on: bool) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.gnome.SessionManager",
    default_service = "org.gnome.SessionManager",
    default_path = "/org/gnome/SessionManager"
)]
trait SessionManager {
    fn logout(&self, mode: u32) -> zbus::Result<()>;
}

/// "Normal" in the description of the interface: the user is asked. The others, which skip the
/// question or ignore programs with unsaved work, are never used.
const WITH_DIALOG: u32 = 0;

/// `ExtensionState` in `js/misc/extensionUtils.js`.
const ACTIVE: f64 = 1.0;
const OUT_OF_DATE: f64 = 4.0;

/// What GNOME Shell has found at login.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    path: PathBuf,
    state: f64,
    is_on: bool,
    error: String,
}

/// What GNOME Shell says.
#[derive(Debug, Clone, PartialEq)]
struct Shell {
    /// `None` if the extension was not there at login.
    known: Option<Known>,
    /// Whether the user has not turned off all extensions.
    allows_any: bool,
    /// Whether the extension answers, and if so, whether it is recent enough.
    running: Option<bool>,
}

impl Known {
    fn new(info: &HashMap<String, OwnedVariant>) -> Option<Self> {
        let text = |name| info.get(name).and_then(|it| <&str>::try_from(it).ok());
        let state = info.get("state").and_then(|it| f64::try_from(it).ok())?;
        let is_on = info.get("enabled").and_then(|it| bool::try_from(it).ok());
        Some(Self {
            path: text("path")?.into(),
            state,
            // Older versions do not tell.
            is_on: is_on.unwrap_or(state == ACTIVE),
            error: text("error").unwrap_or_default().to_owned(),
        })
    }
}

/// Puts together what is on the disk and what GNOME Shell says.
fn judge(copies: &Copies, shell: &Shell, places: &Places) -> Condition {
    if let Some(old) = copies.covering() {
        return Condition::Covered {
            path: old.path.clone(),
            obstacle: places.obstacle(&old.path),
        };
    }
    let Some(used) = copies.used().filter(|used| used.fits()) else {
        let old = copies.used().map(|used| used.path.clone());
        return Condition::Missing { old };
    };
    let path = used.path.clone();
    // GNOME Shell looks for extensions once, when it starts. It does not see a new one, and
    // keeps to the directory it has found.
    let Some(known) = shell.known.as_ref().filter(|it| is_same(&it.path, &path)) else {
        return Condition::NeedsLogin { path };
    };
    if !shell.allows_any || !known.is_on {
        let all = !shell.allows_any;
        return Condition::Off { path, all };
    }
    match shell.running {
        Some(true) => Condition::Works,
        // The file is newer than what was loaded from it.
        Some(false) => Condition::NeedsLogin { path },
        None if known.state == OUT_OF_DATE => Condition::Fails {
            path,
            reason: "it is not made for this version of GNOME".to_owned(),
        },
        None => Condition::Fails {
            path,
            reason: match known.error.as_str() {
                // While the screen is locked, for example.
                "" => "GNOME Shell does not run it at the moment".to_owned(),
                error => error.to_owned(),
            },
        },
    }
}

fn is_same(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        // One of them is gone.
        _ => false,
    }
}

#[cfg(target_os = "linux")]
pub(super) async fn connect() -> Result<Connection, String> {
    let connection = timeout(PATIENCE, Connection::session()).await;
    let connection = connection.map_err(|_| "the session bus does not answer".to_owned())?;
    connection.map_err(|error| format!("cannot use the session bus: {error}"))
}

/// Waits for an answer, but not forever.
async fn answer<T>(call: impl Future<Output = zbus::Result<T>>) -> Result<T, String> {
    match timeout(PATIENCE, call).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => Err("no answer".to_owned()),
    }
}

async fn ask(connection: &Connection) -> Result<Shell, String> {
    let calls = async {
        let extensions = ExtensionsProxy::new(connection).await?;
        let info = extensions.get_extension_info(UUID).await?;
        let ours = ExtensionProxy::new(connection).await?;
        Ok(Shell {
            known: Known::new(&info),
            allows_any: extensions.user_extensions_enabled().await?,
            running: describe(&ours).await.map(|description| {
                let fits = compare(extension_version(&description));
                fits != crate::Extension::Older
            }),
        })
    };
    let shell = answer(calls).await;
    shell.map_err(|reason| format!("GNOME Shell does not tell about its extensions: {reason}"))
}

/// See [`super::look`].
pub(super) async fn look(connection: &Connection, places: &Places) -> Result<Condition, String> {
    let shell = ask(connection).await?;
    let known = shell.known.as_ref().map(|known| known.path.as_path());
    Ok(judge(&places.find(known), &shell, places))
}

/// See [`super::enable`].
pub(super) async fn enable(connection: &Connection, patience: Duration) -> Result<(), String> {
    let calls = async {
        let extensions = ExtensionsProxy::new(connection).await?;
        // Before the other one, which would also change a setting.
        if Known::new(&extensions.get_extension_info(UUID).await?).is_none() {
            return Ok(false);
        }
        if !extensions.user_extensions_enabled().await? {
            extensions.set_user_extensions_enabled(true).await?;
        }
        extensions.enable_extension(UUID).await
    };
    if !answer(calls).await? {
        return Err("GNOME Shell finds the extension at the next login".to_owned());
    }
    // It only changes a setting. GNOME Shell notices that and loads the extension.
    let end = Instant::now() + patience;
    loop {
        let shell = ask(connection).await?;
        match shell.known {
            _ if shell.running.is_some() => return Ok(()),
            Some(known) if !known.error.is_empty() => return Err(known.error),
            _ if Instant::now() > end => return Err("the extension does not start".to_owned()),
            _ => sleep(LOOK).await,
        }
    }
}

/// See [`super::log_out`].
pub(super) async fn log_out(connection: &Connection) -> Result<(), String> {
    answer(async {
        SessionManagerProxy::new(connection)
            .await?
            .logout(WITH_DIALOG)
            .await
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        os::unix::net::UnixStream,
        sync::{Arc, Mutex},
    };

    use zbus::{Variant, connection::Builder, fdo};

    use super::*;
    use crate::{
        extension::{
            Obstacle,
            files::tests::{Computer, everything, install},
        },
        gnome::EXTENSION_VERSION,
    };

    /// What was called, in order.
    type Calls = Arc<Mutex<Vec<String>>>;

    /// GNOME Shell, as far as it matters here.
    struct FakeShell {
        /// Where it has found the extension at login.
        path: Option<PathBuf>,
        is_on: bool,
        allows_any: bool,
        state: f64,
        error: &'static str,
        calls: Calls,
    }

    #[zbus::interface(name = "org.gnome.Shell.Extensions")]
    impl FakeShell {
        fn get_extension_info(&self, uuid: &str) -> HashMap<String, OwnedVariant> {
            assert_eq!(uuid, UUID);
            let Some(path) = &self.path else {
                return HashMap::new();
            };
            let own = |value: Variant<'_>| value.try_into().unwrap();
            HashMap::from([
                ("uuid".to_owned(), own(uuid.into())),
                ("path".to_owned(), own(path.to_str().unwrap().into())),
                ("state".to_owned(), own(self.state.into())),
                ("enabled".to_owned(), own(self.is_on.into())),
                ("error".to_owned(), own(self.error.into())),
            ])
        }

        async fn enable_extension(
            &mut self,
            uuid: &str,
            #[zbus(connection)] connection: &Connection,
        ) -> bool {
            self.calls.lock().unwrap().push(format!("enable {uuid}"));
            if self.path.is_none() {
                return false;
            }
            self.is_on = true;
            if self.error.is_empty() {
                run(connection, EXTENSION_VERSION).await;
            }
            true
        }

        #[zbus(property)]
        fn user_extensions_enabled(&self) -> bool {
            self.allows_any
        }

        #[zbus(property)]
        fn set_user_extensions_enabled(&mut self, on: bool) {
            self.calls.lock().unwrap().push(format!("all {on}"));
            self.allows_any = on;
        }
    }

    /// The session of GNOME.
    struct FakeSession(Calls, bool);

    #[zbus::interface(name = "org.gnome.SessionManager")]
    impl FakeSession {
        fn logout(&self, mode: u32) -> fdo::Result<()> {
            self.0.lock().unwrap().push(format!("logout {mode}"));
            match self.1 {
                true => Ok(()),
                false => Err(fdo::Error::Failed("Logout has been locked down".into())),
            }
        }
    }

    /// The extension as it describes itself. zbus writes no annotations, but the comments of
    /// methods.
    struct Running;
    struct RunningOld;

    #[zbus::interface(name = "org.gnome.Shell.Extensions.Rclinc")]
    impl Running {
        /// <annotation name="org.rclinc.Version" value="2"/>
        fn write_text(&self, _text: &str) {}
    }

    #[zbus::interface(name = "org.gnome.Shell.Extensions.Rclinc")]
    impl RunningOld {
        fn write_text(&self, _text: &str) {}
    }

    /// Lets the extension appear.
    async fn run(connection: &Connection, version: u32) {
        const PATH: &str = "/org/gnome/Shell/Extensions/Rclinc";
        let server = connection.object_server();
        let is_free = match version {
            EXTENSION_VERSION => server.at(PATH, Running).await.unwrap().is_none(),
            _ => server.at(PATH, RunningOld).await.unwrap().is_none(),
        };
        assert!(is_free);
    }

    impl FakeShell {
        /// Turned on and working.
        fn with(path: PathBuf) -> Self {
            Self {
                path: Some(path),
                is_on: true,
                allows_any: true,
                state: ACTIVE,
                error: "",
                calls: Calls::default(),
            }
        }
    }

    /// A session without a bus. Returns both ends and what is called.
    async fn session(
        shell: FakeShell,
        running: Option<u32>,
        may_log_out: bool,
    ) -> (Connection, Connection, Calls) {
        let calls = shell.calls.clone();
        let (server, client) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(server)
            .server(zbus::Guid::generate())
            .p2p()
            .serve_at("/org/gnome/Shell", shell)
            .serve_at(
                "/org/gnome/SessionManager",
                FakeSession(calls.clone(), may_log_out),
            )
            .build();
        let client = Builder::unix_stream(client).p2p().build();
        let (server, client) = tokio::join!(server, client);
        let (server, client) = (server.unwrap(), client.unwrap());
        if let Some(version) = running {
            run(&server, version).await;
        }
        (server, client, calls)
    }

    /// What is found with this GNOME Shell.
    async fn condition(computer: &Computer, shell: FakeShell, running: Option<u32>) -> Condition {
        let (_server, client, calls) = session(shell, running, true).await;
        let condition = look(&client, &computer.places).await.unwrap();
        // Looking changes nothing.
        assert_eq!(*calls.lock().unwrap(), [""; 0]);
        condition
    }

    /// The case of the first computer that was updated to 0.2.0: logging in again does not help.
    #[tokio::test]
    async fn an_old_copy_in_the_home_directory_is_recognised() {
        let computer = Computer::covered();
        let covered = Condition::Covered {
            path: computer.user(),
            obstacle: None,
        };
        let shell = FakeShell::with(computer.user());
        assert_eq!(condition(&computer, shell, Some(1)).await, covered);
        // Also if it is turned off, or GNOME Shell still uses the other one.
        let shell = FakeShell {
            is_on: false,
            ..FakeShell::with(computer.user())
        };
        assert_eq!(condition(&computer, shell, None).await, covered);
        let shell = FakeShell::with(computer.system());
        let running = Some(EXTENSION_VERSION);
        assert_eq!(condition(&computer, shell, running).await, covered);
        // Something that must not be removed is explained.
        fs::write(computer.user().join("notes.txt"), "mine").unwrap();
        let kept = Condition::Covered {
            path: computer.user(),
            obstacle: Some(Obstacle::Foreign),
        };
        let shell = FakeShell::with(computer.user());
        assert_eq!(condition(&computer, shell, Some(1)).await, kept);
    }

    #[tokio::test]
    async fn a_new_login_is_needed_after_an_update() {
        let computer = Computer::new();
        install(&computer.system(), EXTENSION_VERSION);
        let needs_login = Condition::NeedsLogin {
            path: computer.system(),
        };
        // A package has replaced the files, and the old ones are still loaded.
        let shell = FakeShell::with(computer.system());
        assert_eq!(condition(&computer, shell, Some(1)).await, needs_login);
        // It was not there at login.
        let shell = FakeShell {
            path: None,
            ..FakeShell::with(computer.system())
        };
        assert_eq!(condition(&computer, shell, None).await, needs_login);
        // The old copy in the home directory has just been removed.
        let computer = Computer::covered();
        computer.places.remove_old().unwrap();
        let shell = FakeShell::with(computer.user());
        let needs_login = Condition::NeedsLogin {
            path: computer.system(),
        };
        assert_eq!(condition(&computer, shell, Some(1)).await, needs_login);
    }

    #[tokio::test]
    async fn an_extension_that_is_missing_or_turned_off_is_recognised() {
        let computer = Computer::new();
        let unknown = || FakeShell {
            path: None,
            ..FakeShell::with(PathBuf::new())
        };
        let found = condition(&computer, unknown(), None).await;
        assert_eq!(found, Condition::Missing { old: None });
        install(&computer.user(), 1);
        let shell = FakeShell::with(computer.user());
        let found = condition(&computer, shell, Some(1)).await;
        let old = Some(computer.user());
        assert_eq!(found, Condition::Missing { old });

        let computer = Computer::new();
        install(&computer.system(), EXTENSION_VERSION);
        for (is_on, allows_any) in [(false, true), (true, false), (false, false)] {
            let shell = FakeShell {
                is_on,
                allows_any,
                ..FakeShell::with(computer.system())
            };
            let off = Condition::Off {
                path: computer.system(),
                all: !allows_any,
            };
            assert_eq!(condition(&computer, shell, None).await, off);
        }
    }

    #[tokio::test]
    async fn one_that_works_or_fails_is_not_taken_for_anything_else() {
        let computer = Computer::new();
        install(&computer.system(), EXTENSION_VERSION);
        let shell = FakeShell::with(computer.system());
        let running = Some(EXTENSION_VERSION);
        let found = condition(&computer, shell, running).await;
        assert_eq!(found, Condition::Works);
        for (state, error, expected) in [
            (OUT_OF_DATE, "", "not made for this version"),
            (3.0, "TypeError", "TypeError"),
            (2.0, "", "at the moment"),
        ] {
            let shell = FakeShell {
                state,
                error,
                ..FakeShell::with(computer.system())
            };
            let found = condition(&computer, shell, None).await;
            let Condition::Fails { path, reason } = found else {
                panic!("{found:?}");
            };
            assert_eq!(path, computer.system());
            assert!(reason.contains(expected), "{reason}");
        }
    }

    #[tokio::test]
    async fn turning_on_waits_until_the_extension_works() {
        for (allows_any, expected) in [
            (true, vec!["enable rclinc@localhost"]),
            (false, vec!["all true", "enable rclinc@localhost"]),
        ] {
            let computer = Computer::new();
            install(&computer.system(), EXTENSION_VERSION);
            let shell = FakeShell {
                is_on: false,
                allows_any,
                ..FakeShell::with(computer.system())
            };
            let (_server, client, calls) = session(shell, None, true).await;
            enable(&client, PATIENCE).await.unwrap();
            assert_eq!(*calls.lock().unwrap(), expected);
            let found = look(&client, &computer.places).await.unwrap();
            assert_eq!(found, Condition::Works);
        }
    }

    #[tokio::test]
    async fn turning_on_says_why_it_has_failed() {
        // Nothing is changed for an extension that GNOME Shell does not know.
        let unknown = FakeShell {
            path: None,
            allows_any: false,
            ..FakeShell::with(PathBuf::new())
        };
        let (_server, client, calls) = session(unknown, None, true).await;
        let reason = enable(&client, PATIENCE).await.unwrap_err();
        assert!(reason.contains("next login"), "{reason}");
        assert_eq!(*calls.lock().unwrap(), [""; 0]);

        let broken = FakeShell {
            is_on: false,
            error: "TypeError",
            ..FakeShell::with("/nowhere".into())
        };
        let (_server, client, _) = session(broken, None, true).await;
        let reason = enable(&client, PATIENCE).await.unwrap_err();
        assert_eq!(reason, "TypeError");
    }

    #[tokio::test]
    async fn logging_out_leaves_the_question_to_the_system() {
        for may_log_out in [true, false] {
            let computer = Computer::covered();
            let before = everything(&computer.places.home);
            let shell = FakeShell::with(computer.user());
            let (_server, client, calls) = session(shell, Some(1), may_log_out).await;
            let result = log_out(&client).await;
            assert_eq!(*calls.lock().unwrap(), ["logout 0"]);
            match may_log_out {
                true => result.unwrap(),
                false => assert!(result.unwrap_err().contains("locked down")),
            }
            assert_eq!(everything(&computer.places.home), before);
        }
    }

    #[tokio::test]
    async fn without_gnome_shell_nothing_is_claimed() {
        let (server, client) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(server)
            .server(zbus::Guid::generate())
            .p2p()
            .build();
        let client = Builder::unix_stream(client).p2p().build();
        let (_server, client) = tokio::join!(server, client);
        let _server = _server.unwrap();
        let places = Computer::covered().places;
        look(&client.unwrap(), &places).await.unwrap_err();
    }
}
