//! The command line.

use std::{
    ffi::OsString,
    io::{self, IsTerminal, Read, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, anyhow, bail};
use clap::{Parser, Subcommand};
use rclinc_client::{Client, ClientError};
use rclinc_clipboard::{
    extension,
    notify::{self, Notice},
    platform,
    service::LOG_FILE,
};
use rclinc_core::{
    ClipText, Command, DeviceId, DeviceName, Direction, HashPrefix, MAX_TEXT_BYTES, PAIR_ALPN,
    PAIRING_WINDOW, PairingCode, Pause, PeerAddr, SYNC_ALPN, Selection, VersionGap,
    display::harmless, parse_address, v2,
};
use rclinc_net::{NetConfig, PublicDns};
use rclinc_update::{Checker, Version};
use tracing_subscriber::{
    fmt::writer::BoxMakeWriter, layer::SubscriberExt, util::SubscriberInitExt,
};

use crate::{
    Daemon, DaemonSetup, DataDir,
    control::{
        GroupReport, HistoryReport, ImageState, LoggedEvent, NotifyReport, PairingReport,
        PeerReport, Request, Response, StatusReport,
    },
    doctor::{self, DaemonFacts, Facts, Level, Words},
    json,
    logging::LogSettings,
    menu::Menu,
    offline::answer_offline,
    pick::pick,
    reset::{CONFIRMATION, Reset},
    rotation::LogFile,
    service, update,
};
use rclinc_node::{Repetitions, now};

/// Share the clipboard, texts and images, between your own computers.
#[derive(Debug, Parser)]
#[command(name = "rclinc", version = version())]
struct Cli {
    /// Directory for key, state and settings instead of the default one.
    #[arg(long, global = true, value_name = "DIR")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Subcommands,
}

#[derive(Debug, Subcommand)]
enum Subcommands {
    /// Create a key and found a new group with this device as first member.
    Init {
        /// Name of this device.
        #[arg(long)]
        name: Option<DeviceNameArg>,
    },
    /// Show the id of this device.
    Id {
        /// Show it together with each address where this device can be reached, for
        /// `--peer`, `join`, `peers add` and `peers set-addr` on other devices.
        #[arg(long)]
        addr: bool,
    },
    /// Run the daemon in the foreground.
    Daemon,
    /// Show backend, health, members, connections and counters.
    Status {
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
    },
    /// List the members, add one, or say where one is.
    #[command(args_conflicts_with_subcommands = true)]
    Peers {
        #[command(subcommand)]
        command: Option<PeersCommand>,
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
    },
    /// Add a device to the group with a one-time code.
    Pair {
        #[command(subcommand)]
        command: PairCommand,
    },
    /// Join the group of a member that already added this device.
    Join {
        /// Id of the member, optionally followed by its address: <ID>@<IP>:<port>.
        #[arg(value_name = "DEVICE")]
        device: PeerAddr,
    },
    /// List the history without its texts. Images are only described.
    History {
        /// Show the texts as well.
        #[arg(long)]
        show: bool,
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
    },
    /// Put a text or an image from the history into the clipboard again.
    ///
    /// Unless it is the newest entry already, it becomes that on all devices. An image that is
    /// not on this device is fetched first.
    Copy {
        /// Its number in `rclinc history`; 1 is the newest entry.
        #[arg(required_unless_present = "hash")]
        number: Option<usize>,
        /// The beginning of its hash, instead of the number.
        #[arg(long, value_name = "PREFIX", conflicts_with = "number")]
        hash: Option<HashPrefix>,
    },
    /// Choose a text or an image from the history in a menu and copy it again.
    ///
    /// Type to search the texts, or `image` for the images.
    Pick,
    /// Clear the history on all devices.
    Clear,
    /// Permanently remove a member.
    Revoke {
        /// Id of the member.
        device: DeviceId,
        /// Also remove everything it introduced, directly or indirectly.
        #[arg(long)]
        cascade: bool,
    },
    /// Stop sending and receiving texts until `resume`, also after a restart.
    ///
    /// The history still follows the other devices, and revocations and `clear` still
    /// take effect.
    Pause {
        /// Resume after this time: a number followed by s, m or h.
        #[arg(long = "for", value_name = "TIME", value_parser = parse_time)]
        time: Option<Duration>,
    },
    /// End a pause.
    Resume,
    /// Start the daemon whenever you log in.
    ///
    /// This needs no administrator rights.
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
    /// Give this device a new identity, to join again after it was revoked.
    ///
    /// Stops the daemon, deletes the key and the state, and starts the service again if
    /// there was one. The device then has to be paired again.
    Reset {
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
        /// Only show what would be deleted and which commands run.
        #[arg(long)]
        dry_run: bool,
    },
    /// Check what may keep rclinc from working, and say what to do about it.
    ///
    /// Changes nothing. Ends with an error if a check fails.
    Doctor {
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
        /// Replace ids, names, addresses and your home directory, for reports in public.
        #[arg(long)]
        redact: bool,
        /// Only show a notification, to see whether they reach you.
        #[arg(long, conflicts_with_all = ["json", "redact"])]
        notify: bool,
    },
    /// Ask GitHub whether there is a newer version. Nothing is downloaded or installed.
    ///
    /// Only the version of this program is sent. The daemon never does this by itself.
    CheckUpdate {
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
        /// Only for tests: compare as if this program had another version.
        #[arg(long, value_name = "VERSION")]
        as_version: Option<Version>,
    },
    /// Show recent events.
    Events {
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long)]
        json: bool,
    },
    /// Send a text from standard input, as if it had been copied here.
    ///
    /// Everything up to the end of the input is sent unchanged, including a
    /// line break at the end.
    Push {
        /// The text, instead of standard input. Warning: it stays in your shell
        /// history, and other programs and users on this computer can see it in
        /// the list of processes.
        text: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum PeersCommand {
    /// Add a device to the group.
    Add {
        /// Id of the new device, as shown there by `rclinc id`, optionally followed by
        /// its address: <ID>@<IP>:<port>.
        #[arg(value_name = "DEVICE")]
        device: PeerAddr,
        /// Name for the new device.
        #[arg(long)]
        name: DeviceNameArg,
    },
    /// Say where a member is, for networks where it cannot be found automatically.
    ///
    /// Only this device uses the address. It does not change who the member is.
    SetAddr {
        /// Id of the member.
        device: DeviceId,
        /// Its address, <IP>:<port>.
        #[arg(value_parser = parse_address, required_unless_present = "clear")]
        address: Option<SocketAddr>,
        /// Forget the address.
        #[arg(long, conflicts_with = "address")]
        clear: bool,
    },
}

#[derive(Debug, Subcommand)]
enum PairCommand {
    /// On a member: show a code and wait for the new device to enter it.
    Start,
    /// On the new device: enter the code shown by a member.
    Join {
        /// The six digits.
        code: PairingCode,
        /// Id of the member, if it is not on the same local network, optionally
        /// followed by its address: <ID>@<IP>:<port>.
        #[arg(long, value_name = "DEVICE")]
        peer: Option<PeerAddr>,
        /// Name of this device, which the other members will see.
        #[arg(long)]
        name: Option<DeviceNameArg>,
    },
}

#[derive(Debug, Subcommand)]
enum ServiceCommand {
    /// Set it up and start the daemon now.
    Install {
        /// The program to start, instead of this one.
        #[arg(long, value_name = "PATH")]
        binary: Option<PathBuf>,
        /// Replace a service that exists already.
        #[arg(long)]
        replace: bool,
        /// Only show which files would be written and which commands run.
        #[arg(long)]
        dry_run: bool,
    },
    /// Stop the daemon and no longer start it.
    Uninstall {
        /// Only show which files would be removed and which commands run.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show whether it is set up and whether the daemon is running.
    Status {
        /// Only show what would be looked at.
        #[arg(long)]
        dry_run: bool,
        /// Print one JSON object instead, as described in docs/JSON.md.
        #[arg(long, conflicts_with = "dry_run")]
        json: bool,
    },
    /// Stop the daemon until the next login. Without a service, stop it for good.
    Stop {
        /// Only show which commands run.
        #[arg(long)]
        dry_run: bool,
    },
    /// Stop the daemon and start it again, for example after a change of the settings.
    Restart {
        /// Only show which commands run.
        #[arg(long)]
        dry_run: bool,
    },
}

/// The version of the program and of the protocols, which other devices must share, and the
/// commit to tell builds of the same version apart.
fn version() -> String {
    let alpn = |alpn| String::from_utf8_lossy(alpn);
    format!(
        "{}\nsynchronisation protocol {}\nsynchronisation protocol {}\npairing protocol {}\n\
         commit {}",
        env!("CARGO_PKG_VERSION"),
        alpn(SYNC_ALPN),
        alpn(v2::SYNC_ALPN),
        alpn(PAIR_ALPN),
        rclinc_client::COMMIT,
    )
}

/// Lets clap validate device names.
#[derive(Debug, Clone)]
struct DeviceNameArg(DeviceName);

impl std::str::FromStr for DeviceNameArg {
    type Err = rclinc_core::NameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        DeviceName::new(text).map(Self)
    }
}

/// Runs the command given on the command line.
pub fn main() -> anyhow::Result<()> {
    run_as(std::env::args_os())
}

/// Runs the program with these arguments. The first one is its name.
pub fn run_as(arguments: impl IntoIterator<Item = OsString>) -> anyhow::Result<()> {
    let cli = Cli::parse_from(arguments);
    let log = LogSettings::from_variables(|name| std::env::var_os(name))?;
    let default = directories::ProjectDirs::from("", "", "rclinc");
    let default = default.map(|directories| directories.data_local_dir().to_owned());
    let data_dir = cli.data_dir.or_else(|| default.clone());
    let data_dir = data_dir.context("cannot determine the data directory; use --data-dir")?;
    let is_default = default.as_ref() == Some(&data_dir);
    let is_daemon = matches!(cli.command, Subcommands::Daemon);
    let repetitions = is_daemon.then(Repetitions::in_real_time);
    let writer = if is_daemon && !io::stderr().is_terminal() {
        let file = LogFile::new(data_dir.join(LOG_FILE), log.heading());
        BoxMakeWriter::new(move || file.clone())
    } else {
        BoxMakeWriter::new(io::stderr)
    };
    let with_colours = io::stderr().is_terminal();
    let public_dns = PublicDns::default();
    let subscriber = log.subscriber(writer, with_colours, repetitions.clone());
    subscriber.with(public_dns.layer()).init();
    log.warn();
    let runtime = tokio::runtime::Runtime::new().context("cannot start the async runtime")?;
    if let Some(repetitions) = repetitions.clone() {
        runtime.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                repetitions.report();
            }
        });
    }
    let result = runtime.block_on(async {
        match cli.command {
            Subcommands::Daemon => run_daemon(&data_dir, public_dns).await,
            Subcommands::Pair {
                command: PairCommand::Start,
            } => sponsor(&data_dir).await,
            Subcommands::Pick => choose(&data_dir).await,
            Subcommands::Doctor { notify: true, .. } => show_test_notice().await,
            Subcommands::Doctor { json, redact, .. } => diagnose(&data_dir, json, redact).await,
            Subcommands::CheckUpdate { json, as_version } => {
                let own = as_version.unwrap_or_else(Version::own);
                write_out(&update::check(&Checker::default(), own, json).await?)
            }
            Subcommands::Service { command } => {
                write_out(&serve(&data_dir, is_default, command).await?)
            }
            Subcommands::Reset { yes, dry_run } => {
                let reset = Reset::plan(&data_dir, is_default).await?;
                start_over(reset, yes, dry_run).await
            }
            command => {
                let json = matches!(
                    command,
                    Subcommands::Status { json: true }
                        | Subcommands::Peers { json: true, .. }
                        | Subcommands::History { json: true, .. }
                        | Subcommands::Events { json: true }
                );
                let request = into_request(command)?;
                let unnamed = matches!(request, Request::PairJoin { name: None, .. });
                let response = ask(&data_dir, request).await?;
                match json::from_response(&response).filter(|_| json) {
                    Some(object) => write_out(&format!("{object}\n"))?,
                    None => finish(&data_dir, response).await?,
                }
                match unnamed {
                    true => tell_name(&data_dir).await,
                    false => Ok(()),
                }
            }
        }
    });
    if let Some(repetitions) = repetitions {
        repetitions.report_all();
    }
    result
}

/// Tells the user how the others see this device, after it has joined without a choice.
async fn tell_name(data_dir: &Path) -> anyhow::Result<()> {
    match ask(data_dir, Request::Status).await? {
        Response::Status(status) => write_out(&format!(
            "The other members see this device as \"{}\". Next time, `--name` chooses another \
             name.\n",
            status.name
        )),
        response => print(response),
    }
}

/// Shows the history in a menu, then does the same as `copy`.
async fn choose(data_dir: &Path) -> anyhow::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        bail!("`pick` needs a terminal; use `rclinc history --json` in scripts");
    }
    let menu = match ask(data_dir, Request::History { show: true }).await? {
        Response::History(history) => Menu::new(history),
        response => return print(response),
    };
    if menu.is_empty() {
        return write_out("The history is empty.\n");
    }
    let ended = Arc::new(AtomicBool::new(false));
    let end = Arc::clone(&ended);
    let signal = tokio::spawn(async move {
        if platform::terminated().await.is_ok() {
            end.store(true, Ordering::Relaxed);
        }
    });
    let chosen = tokio::task::spawn_blocking(move || pick(menu, &ended)).await?;
    signal.abort();
    let Some(hash) = chosen.context("cannot show the menu")? else {
        bail!("cancelled; the clipboard has not been changed");
    };
    let selection = Selection::Hash(hash.parse()?);
    let response = ask(data_dir, Request::Command(Command::Copy(selection))).await?;
    finish(data_dir, response).await
}

/// Prints an answer. If an image is still on its way, waits for it first.
async fn finish(data_dir: &Path, response: Response) -> anyhow::Result<()> {
    let Response::Fetching { length, hash } = response else {
        return print(response);
    };
    let mut line = PassingLine::new(io::stderr(), io::stderr().is_terminal());
    loop {
        let history = match ask(data_dir, Request::History { show: false }).await? {
            Response::History(history) => history,
            response => return print(response),
        };
        let mut images = history.iter().filter(|entry| entry.hash == hash);
        let state = images.find_map(|entry| Some(entry.image?.state));
        match state {
            Some(ImageState::Here) => break,
            Some(ImageState::Fetching { percent }) => {
                line.show(&format!(
                    "Fetching the image from another device: {percent}%"
                ));
            }
            Some(ImageState::Available | ImageState::Unavailable) => {
                bail!("the image could not be fetched from any connected device")
            }
            None => bail!("the image is no longer in the history"),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    drop(line);
    print(Response::Copied { length, hash })
}

/// Collects the facts for `doctor` without opening the data directory, which could
/// convert files or create them.
async fn diagnose(data_dir: &Path, json: bool, redact: bool) -> anyhow::Result<()> {
    let daemon = match Client::new(data_dir).diagnose().await {
        Ok(diagnosis) => DaemonFacts::Running(Box::new(diagnosis)),
        Err(ClientError::NotRunning) => DaemonFacts::NotRunning,
        Err(error) => DaemonFacts::Unclear(format!("{:#}", anyhow!(error))),
    };
    let control_private = match daemon {
        DaemonFacts::NotRunning => Ok(None),
        _ => platform::control_is_private(data_dir).map(Some),
    };
    let extension = match doctor::needs_extension(&daemon) {
        true => extension::look().await.ok(),
        false => None,
    };
    let facts = Facts {
        version: rclinc_client::VERSION,
        daemon,
        extension,
        at_login: service::at_login(data_dir).ok(),
        key_private: DataDir::key_is_private(data_dir).map_err(|error| error.to_string()),
        identity: DataDir::check_identity(data_dir).map_err(|error| format!("{error:#}")),
        control_private: control_private.map_err(|error| error.to_string()),
        config: DataDir::read_config(data_dir).map_err(|error| format!("{error:#}")),
        firewall: platform::firewall(&service::own_program()?),
    };
    let directories = directories::BaseDirs::new();
    let home = directories.as_ref().map(directories::BaseDirs::home_dir);
    let findings = doctor::examine(&facts, &mut Words::new(redact, home));
    if json {
        write_out(&format!("{}\n", json::from_findings(&findings)))?;
    } else {
        write_out(&doctor::format(&findings))?;
    }
    let failed = findings.iter().filter(|it| it.level == Level::Fail).count();
    if failed > 0 {
        bail!("{failed} of {} checks failed", findings.len());
    }
    Ok(())
}

/// Shows what `reset` does, asks, and does it.
async fn start_over(reset: Option<Reset>, yes: bool, dry_run: bool) -> anyhow::Result<()> {
    let Some(reset) = reset else {
        return write_out("There is nothing to reset: this device has no identity yet.\n");
    };
    write_out(&reset.describe())?;
    if dry_run {
        return write_out(&format!("\n{}", reset.steps()?));
    }
    if !yes {
        if !io::stdin().is_terminal() {
            bail!("nothing has been changed; confirm with --yes, or run this in a terminal");
        }
        write_out(&format!("\nType \"{CONFIRMATION}\" to go on: "))?;
        io::stdout().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if answer.trim() != CONFIRMATION {
            bail!("cancelled; nothing has been changed");
        }
    }
    let done = reset.carry_out(service::PATIENCE).await?;
    write_out(&format!("\n{done}"))
}

async fn show_test_notice() -> anyhow::Result<()> {
    let notice = Notice {
        title: "This is a test",
        body: "rclinc can show notifications on this computer.".to_owned(),
        urgent: false,
    };
    tokio::task::spawn_blocking(move || notify::send_now(&notice))
        .await?
        .map_err(|reason| anyhow!("cannot show a notification: {reason}"))?;
    write_out(
        "The system has accepted a notification. If you do not see it, look at the settings \
         for notifications of your system.\n",
    )
}

async fn serve(
    data_dir: &Path,
    is_default: bool,
    command: ServiceCommand,
) -> anyhow::Result<String> {
    match command {
        ServiceCommand::Install {
            binary,
            replace,
            dry_run,
        } => {
            let options = service::Install {
                binary,
                replace,
                dry_run,
            };
            service::install(data_dir, options).await
        }
        ServiceCommand::Uninstall { dry_run } => service::uninstall(data_dir, dry_run).await,
        ServiceCommand::Status { json: true, .. } => {
            let at_login = service::at_login(data_dir)?;
            let running = service::is_running(data_dir).await;
            Ok(format!("{}\n", json::service(&at_login, running)))
        }
        ServiceCommand::Status { dry_run, .. } => service::status(data_dir, dry_run).await,
        ServiceCommand::Stop { dry_run } => service::stop(data_dir, is_default, dry_run).await,
        ServiceCommand::Restart { dry_run } => {
            service::restart(data_dir, is_default, dry_run).await
        }
    }
}

/// Translates everything that is a single request, which `daemon`, `pick`, `service`,
/// `check-update`, `reset` and `pair start` are not.
fn into_request(command: Subcommands) -> anyhow::Result<Request> {
    Ok(match command {
        Subcommands::Init { name } => Request::Command(Command::Init {
            name: name.map(|name| name.0),
        }),
        Subcommands::Id { addr: true } => Request::Addresses,
        Subcommands::Daemon
        | Subcommands::Pick
        | Subcommands::Doctor { .. }
        | Subcommands::CheckUpdate { .. }
        | Subcommands::Reset { .. }
        | Subcommands::Service { .. }
        | Subcommands::Id { addr: false } => Request::Id,
        Subcommands::Status { .. } => Request::Status,
        Subcommands::Peers { command: None, .. } => Request::Peers,
        Subcommands::Peers {
            command: Some(PeersCommand::Add { device, name }),
            ..
        } => Request::Command(Command::AddMember {
            device,
            name: name.0,
        }),
        Subcommands::Peers {
            // `clear` and the absence of an address are the same thing.
            command: Some(PeersCommand::SetAddr {
                device, address, ..
            }),
            ..
        } => Request::Command(Command::SetAddress { device, address }),
        Subcommands::Pair {
            command: PairCommand::Start,
        } => Request::PairStart,
        Subcommands::Pair {
            command: PairCommand::Join { code, peer, name },
        } => Request::PairJoin {
            code,
            peer,
            name: name.map(|name| name.0),
        },
        Subcommands::Join { device } => Request::Command(Command::Join(device)),
        Subcommands::History { show, .. } => Request::History { show },
        Subcommands::Copy { number, hash } => Request::Command(Command::Copy(match hash {
            Some(prefix) => Selection::Hash(prefix),
            None => Selection::Number(number.unwrap_or_default()),
        })),
        Subcommands::Clear => Request::Command(Command::ClearHistory),
        Subcommands::Revoke { device, cascade } => {
            Request::Command(Command::Revoke { device, cascade })
        }
        Subcommands::Pause { time } => Request::Command(Command::Pause(Pause {
            until: time.map(|time| {
                let time = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
                now().saturating_add(time)
            }),
        })),
        Subcommands::Resume => Request::Command(Command::Resume),
        Subcommands::Events { .. } => Request::Events,
        Subcommands::Push { text } => Request::Command(Command::Push(match text {
            Some(text) => ClipText::new(text),
            None => read_text(io::stdin().lock())?,
        })),
    })
}

/// Reads a time such as `90s`, `30m` or `2h`.
fn parse_time(text: &str) -> Result<Duration, String> {
    let time = || {
        let (number, unit) = text.split_at_checked(text.len().checked_sub(1)?)?;
        let seconds = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3600,
            _ => return None,
        };
        let digits = number.chars().all(|c| c.is_ascii_digit());
        let number: u64 = number.parse().ok().filter(|number| digits && *number > 0)?;
        Some(Duration::from_secs(number.checked_mul(seconds)?))
    };
    time().ok_or_else(|| "a time is a whole number followed by s, m or h, like 30m".to_owned())
}

/// Reads a text, but never much more than may be sent.
fn read_text(input: impl Read) -> anyhow::Result<ClipText> {
    let limit = u64::try_from(MAX_TEXT_BYTES)?.saturating_add(1);
    let mut bytes = Vec::new();
    input
        .take(limit)
        .read_to_end(&mut bytes)
        .context("cannot read the text")?;
    if bytes.len() > MAX_TEXT_BYTES {
        bail!("the text is larger than 1 MiB");
    }
    // The original error would carry the text along.
    let text = String::from_utf8(bytes).map_err(|_| anyhow!("the text is not valid UTF-8"))?;
    Ok(ClipText::new(text))
}

/// Asks the running daemon, or works on the files if there is none.
async fn ask(data_dir: &Path, request: Request) -> anyhow::Result<Response> {
    match Client::new(data_dir).request(&request).await {
        Err(ClientError::NotRunning) => {}
        response => return Ok(response?),
    }
    match DataDir::open(data_dir)? {
        Ok(data_dir) => answer_offline(&data_dir, request),
        Err(_) => bail!("the daemon is starting or stopping; try again in a moment"),
    }
}

/// Shows a pairing code and waits until it has been used.
async fn sponsor(data_dir: &Path) -> anyhow::Result<()> {
    let id = match ask(data_dir, Request::Id).await? {
        Response::Id(id) => id,
        response => return print(response),
    };
    let code = match ask(data_dir, Request::PairStart).await? {
        Response::PairingCode(code) => code,
        response => return print(response),
    };
    let expires = Instant::now() + PAIRING_WINDOW;
    let outcome = async {
        write_out(&format_code(&code, id))?;
        let mut countdown = Countdown::new(io::stdout(), io::stdout().is_terminal());
        loop {
            countdown.show(expires.saturating_duration_since(Instant::now()));
            tokio::time::sleep(Duration::from_millis(500)).await;
            match ask(data_dir, Request::PairStatus).await? {
                Response::Pairing(PairingReport::Waiting) => {}
                response => return anyhow::Ok(response),
            }
        }
    };
    tokio::select! {
        // Listen for signals before the code is shown.
        biased;
        _ = platform::terminated() => {
            ask(data_dir, Request::PairStop).await?;
            bail!("cancelled; the code is void")
        }
        response = outcome => print(response?),
    }
}

fn format_code(code: &PairingCode, id: DeviceId) -> String {
    format!(
        "Run this on the new device within {} minutes:\n\n    \
         rclinc pair join {code}\n\n\
         If it is on another network, run this instead:\n\n    \
         rclinc pair join {code} --peer {id}\n\n",
        PAIRING_WINDOW.as_secs() / 60
    )
}

/// Says how long the code is valid.
struct Countdown<W: Write>(PassingLine<W>);

impl<W: Write> Countdown<W> {
    /// Shows nothing unless `on`.
    fn new(out: W, on: bool) -> Self {
        Self(PassingLine::new(out, on))
    }

    fn show(&mut self, left: Duration) {
        // Rounded up, so that it says 0:00 only when the time is over.
        let left = left.as_millis().div_ceil(1000);
        // The length never changes as long as the minutes have one digit.
        let text = format!("The code expires in {}:{:02}", left / 60, left % 60);
        self.0.show(&text);
    }
}

/// A line on a terminal about something that is going on. It disappears in the end.
struct PassingLine<W: Write> {
    out: W,
    on: bool,
    shown: String,
}

impl<W: Write> PassingLine<W> {
    /// Shows nothing unless `on`.
    fn new(out: W, on: bool) -> Self {
        Self {
            out,
            on,
            shown: String::new(),
        }
    }

    /// Replaces the line by one that is not shorter.
    fn show(&mut self, text: &str) {
        if self.on && text != self.shown {
            self.write(&format!("\r{text}"));
            text.clone_into(&mut self.shown);
        }
    }

    /// Whether anybody can see this does not matter for what is going on.
    fn write(&mut self, text: &str) {
        let _ = self.out.write_all(text.as_bytes());
        let _ = self.out.flush();
    }
}

impl<W: Write> Drop for PassingLine<W> {
    fn drop(&mut self) {
        if !self.shown.is_empty() {
            let blank = " ".repeat(self.shown.len());
            self.write(&format!("\r{blank}\r"));
        }
    }
}

async fn run_daemon(path: &Path, public_dns: PublicDns) -> anyhow::Result<()> {
    let Ok(data_dir) = DataDir::open_patiently(path).await? else {
        bail!("a daemon is already running for {}", path.display());
    };
    let config = data_dir.load_config()?;
    let options = config.backend_options();
    let setup = DaemonSetup {
        data_dir,
        clipboard: Box::new(move |on_change| rclinc_clipboard::open(&options, &on_change)),
        network: NetConfig {
            public_dns,
            ..config.network()?
        },
        direction: config.sync.direction,
        images: config.sync.images,
        notifier: config.notifier(),
    };
    Daemon::start(setup)
        .await?
        .run_until(platform::terminated())
        .await
}

fn print(response: Response) -> anyhow::Result<()> {
    let text = match response {
        Response::Failed(reason) => bail!(reason),
        Response::Done
        | Response::Diagnosis(_)
        | Response::JoinProblem(_)
        | Response::Thumbnail(_)
        | Response::Fetching { .. }
        | Response::Subscribed { .. } => return Ok(()),
        Response::Id(id) => format!("{id}\n"),
        Response::Addresses { addresses, .. } if addresses.is_empty() => {
            bail!("this device knows no address of its own")
        }
        Response::Addresses { device, addresses } => {
            let addresses = addresses.into_iter().map(Some);
            addresses
                .map(|address| format!("{}\n", PeerAddr { device, address }))
                .collect()
        }
        Response::PairingCode(code) => format!("{code}\n"),
        Response::Pairing(PairingReport::Waiting) => "waiting for the new device\n".to_owned(),
        Response::Pairing(PairingReport::Paired { device, name }) => {
            format!("added {name} ({device})\n")
        }
        Response::Pairing(PairingReport::Failed(reason)) => {
            bail!("pairing failed: {reason}; the code is void")
        }
        Response::Pairing(PairingReport::Expired) => {
            bail!("the code has expired; run `rclinc pair start` again to get a new one")
        }
        Response::Paired(sponsor) => format!("paired, joining the group through {sponsor}\n"),
        Response::Status(status) => format_status(&status, now()),
        Response::Peers(peers) => peers.iter().map(format_peer).collect(),
        Response::History(entries) => (1..).zip(&entries).map(format_entry).collect(),
        Response::Copied { length, hash } => format!("copied {length} bytes  {hash}\n"),
        Response::Events(events) => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = now.map_or(0, |now| now.as_secs());
            events
                .iter()
                .map(|event| format_event(event, now))
                .collect()
        }
    };
    write_out(&text)
}

/// Prints `text`. Scripts get it unchanged, a terminal nothing it would obey.
fn write_out(text: &str) -> anyhow::Result<()> {
    let mut out = io::stdout();
    let text = if out.is_terminal() {
        harmless(text)
    } else {
        text.into()
    };
    match out.write_all(text.as_bytes()) {
        // The reader, `head` for instance, has seen enough.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result.context("cannot print the answer"),
    }
}

fn format_status(status: &StatusReport, now: u64) -> String {
    let group = match status.group {
        GroupReport::None => "not in a group".to_owned(),
        GroupReport::Joining(peer) => format!("joining through {peer}"),
        GroupReport::Member => format!(
            "{} members, {} of them connected",
            status.members, status.online
        ),
        GroupReport::Revoked => "THIS DEVICE HAS BEEN REVOKED, nothing is synchronised".to_owned(),
    };
    let (daemon, clipboard) = match &status.clipboard {
        None => ("not running", "-".to_owned()),
        Some(clipboard) => (
            "running",
            match &clipboard.degraded {
                None => format!("{} (ok)", clipboard.backend),
                Some(reason) => format!("{} (degraded: {reason})", clipboard.backend),
            },
        ),
    };
    // Almost nobody will ever see this, so it takes no room otherwise.
    let clock = match status.dropped_clock_exhausted {
        0 => String::new(),
        count => format!(", {count} because the logical clock is used up (see the README)"),
    };
    let ignored = match status.ignored {
        0 => String::new(),
        count => format!(", {count} while paused or receive-only"),
    };
    let notify = match &status.notifications {
        None => "-".to_owned(),
        Some(NotifyReport::On) => "on".to_owned(),
        Some(NotifyReport::Off) => "off".to_owned(),
        Some(NotifyReport::Unsupported) => "not supported on this system".to_owned(),
        Some(NotifyReport::Degraded(reason)) => format!("degraded: {reason}"),
    };
    let direction = match status.direction {
        Direction::Both => "both directions",
        Direction::SendOnly => "send-only",
        Direction::ReceiveOnly => "receive-only",
    };
    let pause = match status.pause {
        None => String::new(),
        Some(Pause { until: None }) => ", PAUSED until `rclinc resume`".to_owned(),
        Some(Pause { until: Some(until) }) => {
            let left = until.saturating_sub(now).div_ceil(1000);
            let left = if left < 60 {
                format!("{left}s")
            } else {
                format!("{}h {:02}m", left / 3600, left % 3600 / 60)
            };
            format!(", PAUSED for another {left}")
        }
    };
    let images = match status.images {
        None => "",
        Some(true) => "images     on\n",
        Some(false) => "images     off\n",
    };
    let public = if status.public_blocked {
        "public     NOT REACHABLE, so devices in other networks may not find this one; see \
         `rclinc doctor`\n"
    } else {
        ""
    };
    let peers = status.peers.iter();
    let peers: String = peers
        .map(|peer| format!("member     {}  {}\n", peer.name, format_connection(peer)))
        .collect();
    format!(
        "device     {} ({})\n\
         daemon     {daemon}\n\
         group      {group}\n\
         {peers}\
         {public}\
         clipboard  {clipboard}\n\
         notify     {notify}\n\
         sync       {direction}{pause}\n\
         {images}\
         history    {} entries\n\
         dropped    {} sensitive, {} too large{clock}{ignored}\n\
         unchecked  {} texts whose sensitivity the backend could not determine\n",
        status.id,
        status.name,
        status.history,
        status.dropped_sensitive,
        status.dropped_too_large,
        status.unknown_sensitivity,
    )
}

fn format_peer(peer: &PeerReport) -> String {
    let state = format_connection(peer);
    let introducer = if peer.introducer == peer.id {
        "founded the group".to_owned()
    } else if peer.introducer_revoked {
        format!("introduced by {} (REVOKED)", peer.introducer.short())
    } else {
        format!("introduced by {}", peer.introducer.short())
    };
    let address = match peer.address {
        Some(address) => format!("  set address {address}"),
        None => String::new(),
    };
    format!(
        "{}  {}  {state}  {introducer}{address}\n",
        peer.id, peer.name
    )
}

const UPDATE_ALL: &str = "install the newest one on all devices";

/// Whether and how a member is connected.
fn format_connection(peer: &PeerReport) -> String {
    match (peer.online, &peer.path) {
        (None, _) => "this device".to_owned(),
        (Some(false), _) => match peer.version_gap {
            None => "offline".to_owned(),
            Some(VersionGap::Other) => format!("OTHER VERSION of rclinc, {UPDATE_ALL}"),
            Some(VersionGap::Newer) => format!("NEWER VERSION of rclinc, {UPDATE_ALL}"),
        },
        (Some(true), None) => "online".to_owned(),
        (Some(true), Some(path)) => {
            let kind = if path.relayed { "relay" } else { "direct" };
            let milliseconds = path.rtt.as_secs_f64() * 1000.0;
            format!("online ({kind}, {}, {milliseconds:.1} ms)", path.remote)
        }
    }
}

fn format_entry((number, entry): (usize, &HistoryReport)) -> String {
    let image = entry.image.map(|image| {
        let state = match image.state {
            ImageState::Here => String::new(),
            ImageState::Fetching { percent } => format!(", on its way ({percent}%)"),
            ImageState::Available => ", on another device".to_owned(),
            ImageState::Unavailable => ", not available".to_owned(),
        };
        format!("  image {}x{}{state}", image.width, image.height)
    });
    let mut line = format!(
        "{number:2}  {}@{}  {}  {} bytes  {}{}\n",
        entry.ts.counter,
        entry.ts.device.short(),
        entry.origin,
        entry.length,
        entry.hash,
        image.unwrap_or_default(),
    );
    if let Some(text) = &entry.text {
        line.push_str(text.as_str());
        line.push('\n');
    }
    line
}

fn format_event(event: &LoggedEvent, now: u64) -> String {
    let age = now.saturating_sub(event.time);
    let age = match age {
        0..60 => format!("{age}s"),
        60..3600 => format!("{}m", age / 60),
        3600..86400 => format!("{}h", age / 3600),
        _ => format!("{}d", age / 86400),
    };
    let level = if event.warning { "WARN" } else { "info" };
    format!("{age:>4} ago  {level}  {}\n", event.text)
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;
    use crate::control::{ImageReport, PathReport};

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn the_version_names_the_protocols() {
        let error = Cli::try_parse_from(["rclinc", "--version"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
        let commit = rclinc_client::COMMIT;
        let expected = format!(
            "rclinc 0.3.0\n\
             synchronisation protocol rclinc/sync/1\n\
             synchronisation protocol rclinc/sync/2\n\
             pairing protocol rclinc/pair/1\n\
             commit {commit}\n"
        );
        assert_eq!(error.to_string(), expected);
    }

    #[test]
    fn every_command_accepts_a_data_directory() {
        let id = "ab".repeat(32);
        for command in [
            "init --name box",
            "id",
            "daemon",
            "status",
            "peers",
            &format!("peers add {id} --name box"),
            &format!("join {id}"),
            "pair start",
            "pair join 012345",
            &format!("pair join 012345 --peer {id} --name box"),
            "history --show",
            "pick",
            "clear",
            &format!("revoke {id} --cascade"),
            "events",
            "reset --yes",
            "reset --dry-run",
            "push text",
        ] {
            let line = format!("rclinc {command} --data-dir /somewhere");
            let cli = Cli::try_parse_from(line.split(' ')).unwrap();
            assert_eq!(cli.data_dir, Some(PathBuf::from("/somewhere")), "{line}");
        }
    }

    #[tokio::test]
    async fn a_short_command_does_not_stop_the_daemon_from_starting() {
        let directory = tempfile::tempdir().unwrap();
        let command = DataDir::open(directory.path()).unwrap().unwrap();
        // The second future runs once the first one had to wait.
        let (opened, ()) = tokio::join!(DataDir::open_patiently(directory.path()), async {
            drop(command)
        });
        let daemon = opened.unwrap();
        assert!(daemon.is_ok());
        let second = DataDir::open_patiently(directory.path()).await.unwrap();
        assert!(second.is_err(), "a real daemon keeps the directory");
    }

    #[test]
    fn a_text_is_read_unchanged_up_to_the_limit() {
        let text = read_text(&b" two\r\nlines\n"[..]).unwrap();
        assert_eq!(text.as_str(), " two\r\nlines\n");
        let largest = vec![b'x'; MAX_TEXT_BYTES];
        assert_eq!(read_text(&largest[..]).unwrap().len(), MAX_TEXT_BYTES);
        // Endless input: reading everything first would never return.
        let error = read_text(io::repeat(b'x')).unwrap_err();
        assert!(error.to_string().contains("larger than"));
        let error = read_text(&b"private \xff"[..]).unwrap_err();
        assert_eq!(format!("{error:#}"), "the text is not valid UTF-8");
    }

    #[test]
    fn the_status_tells_how_each_member_is_connected() {
        let name = |name: &str| DeviceName::new(name).unwrap();
        let peer = |label, online, path: Option<(bool, u64)>| PeerReport {
            id: DeviceId::from_bytes([1; 32]),
            name: name(label),
            introducer: DeviceId::from_bytes([1; 32]),
            introducer_revoked: false,
            online: Some(online),
            path: path.map(|(relayed, micros)| PathReport {
                relayed,
                remote: if relayed {
                    "relay.example"
                } else {
                    "192.0.2.8:7420"
                }
                .to_owned(),
                rtt: Duration::from_micros(micros),
            }),
            address: (label == "far").then(|| "192.0.2.7:7420".parse().unwrap()),
            version_gap: None,
            about: None,
            kind: Default::default(),
        };
        let peers = vec![
            peer("near", true, Some((false, 1_240))),
            peer("far", true, Some((true, 85_000))),
            peer("switching", true, None),
            peer("away", false, None),
        ];
        assert!(format_peer(&peers[1]).ends_with("  set address 192.0.2.7:7420\n"));
        assert!(!format_peer(&peers[0]).contains("address"));
        for (gap, words) in [
            (
                VersionGap::Other,
                "OTHER VERSION of rclinc, install the newest one",
            ),
            (
                VersionGap::Newer,
                "NEWER VERSION of rclinc, install the newest one",
            ),
        ] {
            let version_gap = Some(gap);
            let peer = PeerReport {
                version_gap,
                ..peers[3].clone()
            };
            assert!(format_peer(&peer).contains(words));
            // Whatever is connected fits.
            let peer = PeerReport {
                version_gap,
                ..peers[0].clone()
            };
            assert!(!format_peer(&peer).contains("VERSION"));
        }
        assert!(format_peer(&peers[1]).contains("  far  online (relay, relay.example, 85.0 ms)  "));
        let mut status = StatusReport {
            id: DeviceId::from_bytes([2; 32]),
            name: name("here"),
            group: GroupReport::Member,
            clipboard: None,
            notifications: None,
            members: 5,
            online: 3,
            peers,
            history: 0,
            dropped_sensitive: 0,
            dropped_too_large: 0,
            dropped_clock_exhausted: 0,
            unknown_sensitivity: 0,
            ignored: 0,
            direction: Direction::Both,
            pause: None,
            public_blocked: false,
            images: None,
        };
        let text = format_status(&status, 0);
        assert!(!text.contains("public"));
        status.public_blocked = true;
        let blocked = format_status(&status, 0);
        let line = "\npublic     NOT REACHABLE, so devices in other networks may not find this \
                    one; see `rclinc doctor`\n";
        assert_eq!(blocked.replacen(line, "\n", 1), text);
        status.public_blocked = false;
        let expected = "\
            group      5 members, 3 of them connected\n\
            member     near  online (direct, 192.0.2.8:7420, 1.2 ms)\n\
            member     far  online (relay, relay.example, 85.0 ms)\n\
            member     switching  online\n\
            member     away  offline\n\
            clipboard  -\n\
            notify     -\n\
            sync       both directions\n";
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("clock") && !text.contains("paused"));
        assert!(!text.contains("images"));
        for (images, line) in [(true, "images     on"), (false, "images     off")] {
            status.images = Some(images);
            let text = format_status(&status, 0);
            assert!(text.contains(&format!("both directions\n{line}\nhistory")));
        }

        status.direction = Direction::ReceiveOnly;
        status.ignored = 3;
        let mut line = |until, now| {
            status.pause = Some(Pause { until });
            let text = format_status(&status, now);
            assert!(text.contains(", 3 while paused or receive-only\n"));
            let line = text
                .lines()
                .find_map(|line| line.strip_prefix("sync       "));
            line.unwrap().to_owned()
        };
        let forever = "receive-only, PAUSED until `rclinc resume`";
        assert_eq!(line(None, 0), forever);
        for (left, expected) in [
            (0, "0s"),
            (1, "1s"),
            (59_000, "59s"),
            (60_000, "0h 01m"),
            (7_260_000, "2h 01m"),
        ] {
            let expected = format!("receive-only, PAUSED for another {expected}");
            assert_eq!(line(Some(5_000 + left), 5_000), expected);
        }
    }

    #[test]
    fn an_image_in_the_history_takes_one_line() {
        let line = |state| {
            let entry = HistoryReport {
                ts: rclinc_core::LamportTs {
                    counter: 7,
                    device: DeviceId::from_bytes([0xab; 32]),
                },
                origin: "laptop".to_owned(),
                length: 1_234,
                hash: "0123abcd".to_owned(),
                text: None,
                image: Some(ImageReport {
                    width: 1920,
                    height: 1080,
                    state,
                }),
            };
            format_entry((3, &entry))
        };
        let start = " 3  7@ababababab  laptop  1234 bytes  0123abcd  image 1920x1080";
        for (state, words) in [
            (ImageState::Here, ""),
            (ImageState::Fetching { percent: 45 }, ", on its way (45%)"),
            (ImageState::Available, ", on another device"),
            (ImageState::Unavailable, ", not available"),
        ] {
            assert_eq!(line(state), format!("{start}{words}\n"));
        }
    }

    #[test]
    fn the_countdown_stays_on_one_line_and_disappears() {
        let show = |on| {
            let mut out = Vec::new();
            let mut countdown = Countdown::new(&mut out, on);
            for millis in [300_000, 299_600, 299_000, 59_001, 1, 0] {
                countdown.show(Duration::from_millis(millis));
            }
            drop(countdown);
            String::from_utf8(out).unwrap()
        };
        let line = |time| format!("\rThe code expires in {time}");
        let expected = ["5:00", "4:59", "1:00", "0:01", "0:00"].map(line).concat();
        let blank = " ".repeat(line("0:00").len() - 1);
        assert_eq!(show(true), format!("{expected}\r{blank}\r"));
        assert_eq!(show(false), "", "nothing for files and pipes");
    }

    #[test]
    fn times_are_whole_numbers_with_a_unit() {
        for (text, seconds) in [("90s", 90), ("30m", 1_800), ("2h", 7_200)] {
            assert_eq!(parse_time(text), Ok(Duration::from_secs(seconds)));
        }
        let too_much = format!("{}h", u64::MAX);
        for text in [
            "", "m", "30", "0s", "-1m", "+1m", "1.5h", "1 h", "1d", "1分", &too_much,
        ] {
            assert!(parse_time(text).is_err(), "{text}");
        }
    }

    #[test]
    fn event_ages_are_rounded_down() {
        let event = |time| LoggedEvent {
            time,
            warning: true,
            text: "x".to_owned(),
            kind: rclinc_client::EventKind::ClockExhausted,
            number: 0,
        };
        let age = |time| format_event(&event(time), 100_000);
        assert_eq!(age(99_999), "  1s ago  WARN  x\n");
        assert_eq!(age(96_000), "  1h ago  WARN  x\n");
        assert_eq!(age(200_000), "  0s ago  WARN  x\n");
    }
}
