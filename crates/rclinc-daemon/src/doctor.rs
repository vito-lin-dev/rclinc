//! `rclinc doctor`: what may keep rclinc from working, and what to do about it.
//!
//! [`examine`] judges facts and changes nothing. Whatever identifies the user or a
//! device passes through [`Words`], which can replace it for reports in public.

use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
};

use rclinc_client::ExtensionReport as Extension;
use rclinc_clipboard::{extension::Condition, platform::Firewall};
use rclinc_core::{DeviceId, Direction, VersionGap};
use rclinc_net::{NetConfig, RelayChoice};

use crate::{
    Config,
    control::{Diagnosis, GroupReport, PathReport, PeerReport, StatusReport},
    service::AtLogin,
};

/// How bad it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Ok,
    /// Something may not work, or not as expected.
    Warn,
    /// Something does not work.
    Fail,
}

/// The result of one check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    /// A fixed name, also for programs.
    pub(crate) check: &'static str,
    pub(crate) level: Level,
    pub(crate) text: String,
    /// What to do about it.
    pub(crate) advice: Option<String>,
}

/// What the daemon says.
#[derive(Debug, Clone)]
pub(crate) enum DaemonFacts {
    NotRunning,
    /// Something answers, but not as it should. The reason is for people.
    Unclear(String),
    Running(Box<Diagnosis>),
}

/// Everything the checks look at.
#[derive(Debug)]
pub(crate) struct Facts {
    /// Version of this program.
    pub(crate) version: &'static str,
    pub(crate) daemon: DaemonFacts,
    /// What starts at login, unless that cannot be found out.
    pub(crate) at_login: Option<AtLogin>,
    /// Whether nobody else can use the private key. `None` if there is no key yet.
    pub(crate) key_private: Result<Option<bool>, String>,
    /// Whether key and state belong together.
    pub(crate) identity: Result<(), String>,
    /// The same for the control channel, `None` without a daemon.
    pub(crate) control_private: Result<Option<bool>, String>,
    pub(crate) config: Result<Config, String>,
    pub(crate) firewall: Firewall,
    /// How things are with the extension for GNOME Shell, if the daemon needs it and that can
    /// be found out.
    pub(crate) extension: Option<Condition>,
}

/// Says things in words, on request without what identifies somebody.
#[derive(Debug, Default)]
pub(crate) struct Words {
    redact: bool,
    home: Option<String>,
    // The position in each list is the number shown instead.
    devices: Vec<DeviceId>,
    names: Vec<String>,
    addresses: Vec<IpAddr>,
    relays: Vec<String>,
}

fn number<T: PartialEq>(known: &mut Vec<T>, value: T) -> usize {
    let position = known.iter().position(|other| *other == value);
    position.unwrap_or_else(|| {
        known.push(value);
        known.len() - 1
    }) + 1
}

impl Words {
    pub(crate) fn new(redact: bool, home: Option<&Path>) -> Self {
        let home = home.map(|home| home.display().to_string());
        Self {
            redact,
            home: home.filter(|home| home.len() > 1),
            ..Self::default()
        }
    }

    fn device(&mut self, id: DeviceId) -> String {
        if self.redact {
            return format!("<device-{}>", number(&mut self.devices, id));
        }
        id.short()
    }

    fn name(&mut self, name: &str) -> String {
        if self.redact {
            return format!("<name-{}>", number(&mut self.names, name.to_owned()));
        }
        name.to_owned()
    }

    /// The port stays, because it tells whether the setting for it works.
    fn address(&mut self, address: SocketAddr) -> String {
        if self.redact {
            return format!("{}:{}", self.ip(address.ip()), address.port());
        }
        address.to_string()
    }

    fn ip(&mut self, ip: IpAddr) -> String {
        format!("<address-{}>", number(&mut self.addresses, ip))
    }

    /// Relays of one's own often have the name of their owner. Takes the URL or only the
    /// name of the host.
    fn relay(&mut self, relay: &str) -> String {
        if self.redact {
            let host = relay.split_once("://").map_or(relay, |(_, rest)| rest);
            let host = host.split('/').next().unwrap_or(host);
            let port = host.rfind(':').filter(|at| !host[*at..].contains(']'));
            let host = port.map_or(host, |at| &host[..at]).to_owned();
            return format!("<relay-{}>", number(&mut self.relays, host));
        }
        relay.to_owned()
    }

    /// Where a path leads.
    fn remote(&mut self, path: &PathReport) -> String {
        match path.remote.parse() {
            Ok(address) if !path.relayed => self.address(address),
            _ => self.relay(&path.remote),
        }
    }

    /// A text from elsewhere, for example an error of the system.
    pub(crate) fn text(&mut self, text: &str) -> String {
        if !self.redact {
            return text.to_owned();
        }
        let text = match &self.home {
            Some(home) => text.replace(home, "<home>"),
            None => text.to_owned(),
        };
        let separates = |c: char| c.is_whitespace() || "\"'(),;<>=/@".contains(c);
        let mut result = String::new();
        for part in text.split_inclusive(separates) {
            let word = part.trim_end_matches(|c| separates(c) || c == '.' || c == ':');
            let rest = &part[word.len()..];
            if let Ok(address) = word.parse::<SocketAddr>() {
                result.push_str(&self.address(address));
            } else if let Some((ip, port)) = ip_in(word) {
                result.push_str(&self.ip(ip));
                result.push_str(port);
            } else if let Ok(device) = word.parse::<DeviceId>() {
                result.push_str(&self.device(device));
            } else {
                result.push_str(word);
            }
            result.push_str(rest);
        }
        result
    }
}

/// Finds an address with something behind it that makes it invalid, such as the name of a
/// network interface or a port that is too large.
fn ip_in(word: &str) -> Option<(IpAddr, &str)> {
    let whole = (!word.contains("]:")).then_some((word, ""));
    let colon = word.rfind(':').map(|at| word.split_at(at));
    whole.into_iter().chain(colon).find_map(|(ip, rest)| {
        let ip = ip.trim_matches(['[', ']']);
        let ip = ip.split_once('%').map_or(ip, |(ip, _)| ip);
        Some((ip.parse().ok()?, rest))
    })
}

fn finding(check: &'static str, level: Level, text: impl Into<String>) -> Finding {
    Finding {
        check,
        level,
        text: text.into(),
        advice: None,
    }
}

fn ok(check: &'static str, text: impl Into<String>) -> Finding {
    finding(check, Level::Ok, text)
}

fn warn(check: &'static str, text: impl Into<String>, advice: impl Into<String>) -> Finding {
    Finding {
        advice: Some(advice.into()),
        ..finding(check, Level::Warn, text)
    }
}

fn fail(check: &'static str, text: impl Into<String>, advice: impl Into<String>) -> Finding {
    Finding {
        advice: Some(advice.into()),
        ..finding(check, Level::Fail, text)
    }
}

/// Judges the facts. Checks that need a daemon are left out if there is none.
pub(crate) fn examine(facts: &Facts, words: &mut Words) -> Vec<Finding> {
    let mut findings = vec![
        check_version(facts, words),
        check_daemon(facts, words),
        check_key(facts, words),
    ];
    findings.extend(check_control(facts, words));
    findings.push(check_settings(facts, words));
    if let DaemonFacts::Running(daemon) = &facts.daemon {
        findings.push(check_clipboard(&daemon.status, words));
        findings.extend(check_extension(daemon, facts.extension.as_ref(), words));
        findings.push(check_sync(&daemon.status));
        findings.push(check_network(daemon, words));
        findings.push(check_dns(daemon));
        findings.extend(check_members(&daemon.status, words));
        findings.push(check_firewall(&facts.firewall, &daemon.status, words));
        findings.push(check_clock(daemon));
    }
    findings
}

/// How to get rid of a daemon of another version.
fn replace_daemon(facts: &Facts, words: &mut Words) -> Option<String> {
    let Some(AtLogin::Other(program)) = &facts.at_login else {
        return None;
    };
    Some(format!(
        "Another copy starts at login: {}. Update that one, or let this one take its place with \
         `rclinc service install --replace`. Restarting does not help.",
        words.text(&program.display().to_string())
    ))
}

fn check_version(facts: &Facts, words: &mut Words) -> Finding {
    let own = facts.version;
    match &facts.daemon {
        DaemonFacts::NotRunning => ok("version", format!("{own}; no daemon to compare with")),
        DaemonFacts::Running(daemon) if daemon.version == own => {
            ok("version", format!("{own}, the same as the daemon"))
        }
        DaemonFacts::Running(daemon) => warn(
            "version",
            format!(
                "this program is {own}, but the daemon is {}",
                daemon.version
            ),
            replace_daemon(facts, words)
                .unwrap_or_else(|| "Restart the daemon after an update.".to_owned()),
        ),
        DaemonFacts::Unclear(_) => warn(
            "version",
            format!("{own}; the version of the daemon is not known"),
            replace_daemon(facts, words).unwrap_or_else(|| {
                "It is probably older or newer than this program. Restart it.".to_owned()
            }),
        ),
    }
}

fn check_daemon(facts: &Facts, words: &mut Words) -> Finding {
    let installed = facts.at_login.as_ref();
    let installed = installed.map(|at_login| *at_login != AtLogin::Nothing);
    match (&facts.daemon, installed) {
        (DaemonFacts::Running(_), Some(true)) => ok("daemon", "running, and starts at login"),
        (DaemonFacts::Running(_), Some(false)) => warn(
            "daemon",
            "running, but does not start at login",
            "`rclinc service install` changes that.",
        ),
        (DaemonFacts::Running(_), None) => ok(
            "daemon",
            "running; whether it starts at login could not be found out",
        ),
        (DaemonFacts::Unclear(reason), _) => fail(
            "daemon",
            format!("does not answer properly: {}", words.text(reason)),
            replace_daemon(facts, words).unwrap_or_else(|| "Restart the daemon.".to_owned()),
        ),
        (DaemonFacts::NotRunning, installed) => fail(
            "daemon",
            "NOT RUNNING, so clipboard, network and members have not been checked",
            if installed == Some(true) {
                "There is a service for it. `rclinc service status` shows where its log is, which \
                 is limited to 5 MiB and one older file."
            } else {
                "Start it with `rclinc service install`, or with `rclinc daemon` to try it."
            },
        ),
    }
}

fn check_key(facts: &Facts, words: &mut Words) -> Finding {
    if let Err(reason) = &facts.identity {
        // Deleting files under a running daemon has no effect until it ends.
        let text = format!("the daemon will not start with it: {}", words.text(reason));
        let advice = "See \"Starting over with a new group\" in the README.";
        return fail("key", text, advice);
    }
    match &facts.key_private {
        Ok(Some(true)) => ok("key", "only you can read the private key"),
        Ok(None) => warn(
            "key",
            "this device has no key yet",
            "`rclinc init` founds a group, `rclinc pair join` joins one.",
        ),
        Ok(Some(false)) => fail(
            "key",
            "OTHERS CAN READ the private key and act as this device",
            "Revoke this device from another member and set it up again with a new key.",
        ),
        Err(reason) => fail(
            "key",
            format!("cannot find out who can read it: {}", words.text(reason)),
            "Look at the permissions of `identity.key` in the data directory.",
        ),
    }
}

fn check_control(facts: &Facts, words: &mut Words) -> Option<Finding> {
    Some(match &facts.control_private {
        Ok(None) => return None,
        Ok(Some(true)) => ok("control", "only you can give orders to the daemon"),
        Ok(Some(false)) => fail(
            "control",
            "OTHERS CAN GIVE ORDERS to the daemon and read the history",
            "Restart the daemon, which sets the permissions again.",
        ),
        Err(reason) => warn(
            "control",
            format!("cannot find out who can use it: {}", words.text(reason)),
            "Restart the daemon, which sets the permissions again.",
        ),
    })
}

fn check_settings(facts: &Facts, words: &Words) -> Finding {
    let problem = match &facts.config {
        Ok(config) => match config.network() {
            Ok(network) if differ(&network, config.sync.direction, &facts.daemon) => {
                return warn(
                    "settings",
                    "`config.toml` has changed since the daemon started",
                    "Restart the daemon to use the new settings.",
                );
            }
            Ok(_) => return ok("settings", "`config.toml` has no mistakes"),
            Err(_) if words.redact => "a mistake in the part `[relay]` of `config.toml`".to_owned(),
            Err(error) => format!("{error:#}"),
        },
        // Such errors quote the file, which can contain anything.
        Err(error) if words.redact => match position(error) {
            Some(position) => format!("a mistake in `config.toml` {position}"),
            None => "`config.toml` cannot be used".to_owned(),
        },
        Err(error) => error.clone(),
    };
    let advice = if words.redact {
        "Correct it. The daemon does not start with it. Without --redact, you see more."
    } else {
        "Correct it. The daemon does not start with it."
    };
    fail("settings", problem, advice)
}

/// Whether the running daemon uses other settings than those in the file.
fn differ(file: &NetConfig, direction: Direction, daemon: &DaemonFacts) -> bool {
    let DaemonFacts::Running(daemon) = daemon else {
        return false;
    };
    let relay = file.relay != RelayChoice::Disabled;
    (file.mdns, file.dns, relay, direction)
        != (
            daemon.mdns,
            daemon.dns,
            daemon.relay,
            daemon.status.direction,
        )
}

/// Finds "at line 1, column 2" in an error of the parser.
fn position(error: &str) -> Option<String> {
    let numbers = |text: &str| {
        let (line, rest) = text.split_once(", column ")?;
        let column: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let (line, column) = (line.parse::<u32>().ok()?, column.parse::<u32>().ok()?);
        Some(format!("at line {line}, column {column}"))
    };
    error.split("at line ").skip(1).find_map(numbers)
}

fn check_clipboard(status: &StatusReport, words: &mut Words) -> Finding {
    let Some(clipboard) = &status.clipboard else {
        return fail("clipboard", "not known", "Restart the daemon.");
    };
    let name = &clipboard.backend;
    match (
        &clipboard.degraded,
        name.as_str(),
        status.unknown_sensitivity,
    ) {
        (Some(reason), "none", _) => fail(
            "clipboard",
            format!("no access: {}", words.text(reason)),
            "Start the daemon in your graphical session. On GNOME, install the extension.",
        ),
        (Some(reason), ..) => warn(
            "clipboard",
            format!("{name} works only partially: {}", words.text(reason)),
            "The reason tells what is missing.",
        ),
        (None, "none", _) => warn(
            "clipboard",
            "turned off in the settings, so nothing is shared",
            "Remove `clipboard.backend` from `config.toml`.",
        ),
        (None, _, 1..) => warn(
            "clipboard",
            format!(
                "{name}; it could not tell whether {} shared texts were sensitive",
                status.unknown_sensitivity
            ),
            "Passwords may have been among them. Pause before you copy one.",
        ),
        (None, _, 0) => ok("clipboard", format!("{name} works")),
    }
}

/// Whether the daemon wants the extension for GNOME Shell, going by what it says.
pub(crate) fn needs_extension(daemon: &DaemonFacts) -> bool {
    let DaemonFacts::Running(daemon) = daemon else {
        return false;
    };
    let clipboard = daemon.status.clipboard.as_ref();
    let reason = clipboard.and_then(|clipboard| clipboard.degraded.as_ref());
    // Without it, the daemon uses another clipboard and says so.
    daemon.extension.is_some() || reason.is_some_and(|reason| reason.starts_with("gnome: "))
}

fn check_extension(
    daemon: &Diagnosis,
    condition: Option<&Condition>,
    words: &mut Words,
) -> Option<Finding> {
    if let Some(finding) = condition.and_then(|condition| explain_extension(condition, words)) {
        return Some(finding);
    }
    let update = "Install the extension that belongs to this version, then log out and in again.";
    let clipboard = daemon.status.clipboard.as_ref()?;
    Some(match daemon.extension? {
        _ if clipboard.degraded.is_some() => fail(
            "extension",
            "the GNOME Shell extension does not answer",
            "Unlock the screen and look whether the extension is turned on.",
        ),
        Extension::Fits => ok("extension", "answers and fits the daemon"),
        Extension::Older => warn(
            "extension",
            "the GNOME Shell extension is older than the daemon",
            update,
        ),
        Extension::Newer => warn(
            "extension",
            "the GNOME Shell extension is newer than the daemon",
            "Update rclinc.",
        ),
    })
}

/// Tells which of several similar problems it is. `None` if it works, as far as GNOME Shell
/// knows.
fn explain_extension(condition: &Condition, words: &mut Words) -> Option<Finding> {
    let mut show = |path: &Path| words.text(&path.display().to_string());
    let login = "Log out and in again.";
    let (text, advice) = match condition {
        Condition::Works => return None,
        Condition::NeedsLogin { path } => (
            format!(
                "GNOME does not use the extension in {} yet, which it only looks for at login",
                show(path)
            ),
            login.to_owned(),
        ),
        Condition::Covered {
            path,
            obstacle: None,
        } => (
            format!(
                "an old copy of the extension in {} is used instead of the new one",
                show(path)
            ),
            "Remove it with the button in \"Check\" of the app, or remove that directory \
             yourself. Then log out and in again; without removing it, that does not help."
                .to_owned(),
        ),
        Condition::Covered {
            path,
            obstacle: Some(obstacle),
        } => (
            format!(
                "an old copy of the extension in {} is used instead of the new one",
                show(path)
            ),
            format!(
                "rclinc does not remove it, because {obstacle}. Move it somewhere else yourself. \
                 Then log out and in again; without moving it, that does not help."
            ),
        ),
        Condition::Off { path, all } => (
            match all {
                true => format!(
                    "the extension in {} does not run, because all extensions are turned off",
                    show(path)
                ),
                false => format!("the extension in {} is turned off", show(path)),
            },
            format!(
                "Turn it on with the button in \"Check\" of the app, or with {}`gnome-extensions \
                 enable rclinc@localhost`.",
                match all {
                    true => "`gsettings set org.gnome.shell disable-user-extensions false` and ",
                    false => "",
                }
            ),
        ),
        Condition::Missing { old } => (
            match old {
                Some(path) => format!(
                    "the extension in {} is too old, and there is no other one",
                    show(path)
                ),
                None => "the GNOME Shell extension is not installed".to_owned(),
            },
            "The package of the app for your system contains it. Without a package, see \
             gnome-extension/README.md. Then log out and in again."
                .to_owned(),
        ),
        Condition::Fails { path, reason } => (
            format!(
                "the extension in {} is turned on, but does not work: {}",
                show(path),
                words.text(reason)
            ),
            "Unlock the screen. If that does not help, log out and in again.".to_owned(),
        ),
    };
    let level = match condition {
        Condition::NeedsLogin { .. } | Condition::Covered { .. } => warn,
        _ => fail,
    };
    Some(level("extension", text, advice))
}

fn check_sync(status: &StatusReport) -> Finding {
    if status.pause.is_some() {
        return warn(
            "sync",
            "paused, so no texts are sent or received",
            "`rclinc resume` ends the pause.",
        );
    }
    let one_way = |text| {
        let advice = "This is `sync.direction` in `config.toml`.";
        warn("sync", text, advice)
    };
    match status.direction {
        Direction::Both => ok("sync", "texts are sent and received"),
        Direction::SendOnly => one_way("texts are only sent, not received"),
        Direction::ReceiveOnly => one_way("texts are only received, not sent"),
    }
}

fn check_network(daemon: &Diagnosis, words: &mut Words) -> Finding {
    let on = |on| if on { "on" } else { "off" };
    let addresses = daemon.addresses.iter();
    let addresses: Vec<_> = addresses.map(|address| words.address(*address)).collect();
    let connected = daemon.relays.iter().find(|relay| relay.connected);
    let relay = match (daemon.relay, connected) {
        (false, _) => "off".to_owned(),
        (true, Some(relay)) => format!("connected to {}", words.relay(&relay.url)),
        (true, None) => "NOT CONNECTED".to_owned(),
    };
    let text = format!(
        "listening on {}; mDNS {}, DNS {}, relay {relay}",
        if addresses.is_empty() {
            "no address".to_owned()
        } else {
            addresses.join(", ")
        },
        on(daemon.mdns),
        on(daemon.dns),
    );
    if addresses.is_empty() {
        let advice = "Connect this computer to a network, or correct `network.bind`.";
        return fail("network", text, advice);
    }
    if daemon.relay && connected.is_none() {
        let text = format!("{text}. {BLOCKED}");
        return warn("network", text, PUBLIC_ADVICE);
    }
    ok("network", text)
}

/// What it means if a public service cannot be reached.
const BLOCKED: &str = "Perhaps there is no internet connection, or a firewall or security \
                       software blocks it. Devices in the same local network still find each \
                       other, but those in other networks may not find this one";

/// From the simplest case to the one that others have to decide.
const PUBLIC_ADVICE: &str = "If your devices are always in the same local network, turn off \
                             `discovery.dns` and the relay in `config.toml`. Otherwise use a \
                             relay of your own, or tell where the others are with `rclinc peers \
                             set-addr`. On a computer of a company, ask its IT department first.";

/// Only repeats what the daemon knows. Trying it here could set off an alarm once more.
fn check_dns(daemon: &Diagnosis) -> Finding {
    match (daemon.dns, daemon.dns_reached) {
        (false, _) => ok("dns", "the public DNS service is not used"),
        (true, Some(true)) => ok(
            "dns",
            "this device is registered with the public DNS service",
        ),
        (true, None) => ok(
            "dns",
            "not known yet whether the public DNS service can be reached",
        ),
        (true, Some(false)) => warn(
            "dns",
            format!("this computer CANNOT REACH the public DNS service. {BLOCKED}"),
            PUBLIC_ADVICE,
        ),
    }
}

fn check_members(status: &StatusReport, words: &mut Words) -> Vec<Finding> {
    match status.group {
        GroupReport::Member if !status.peers.is_empty() => {
            let peers = status.peers.iter();
            peers.map(|peer| check_member(peer, words)).collect()
        }
        GroupReport::Member => vec![warn(
            "members",
            "this device is alone in its group",
            "`rclinc pair start` adds another one.",
        )],
        GroupReport::Joining(sponsor) => vec![warn(
            "members",
            format!(
                "waiting for {} to let this device in",
                words.device(sponsor)
            ),
            "That device has to be running and reachable.",
        )],
        GroupReport::None => vec![warn(
            "members",
            "this device is in no group",
            "`rclinc init` founds one, `rclinc pair join` joins one.",
        )],
        GroupReport::Revoked => vec![fail(
            "members",
            "this device has been removed from the group",
            "See \"Starting over with a new group\" in the README.",
        )],
    }
}

fn check_member(peer: &PeerReport, words: &mut Words) -> Finding {
    let who = format!(
        "{} ({})",
        words.name(peer.name.as_str()),
        words.device(peer.id)
    );
    if peer.online == Some(true) {
        let way = match &peer.path {
            Some(path) if path.relayed => {
                format!("connected through a relay, {}", words.remote(path))
            }
            Some(path) => format!("connected directly, {}", words.remote(path)),
            None => "connected".to_owned(),
        };
        return ok("members", format!("{who} is {way}"));
    }
    if let Some(gap) = peer.version_gap {
        let version = match gap {
            VersionGap::Other => "another version",
            VersionGap::Newer => "a newer version",
        };
        let mut advice = "Install the newest version on all devices.".to_owned();
        if let (VersionGap::Other, Some(address)) = (gap, peer.address) {
            advice += &format!(
                " If they have it already, compare {}, the address set for it, with \
                 `rclinc id --addr` there: another program may be answering.",
                words.address(address)
            );
        }
        return fail(
            "members",
            format!("{who} uses {version} of rclinc, so nothing can be shared with it"),
            advice,
        );
    }
    match peer.address {
        Some(address) => warn(
            "members",
            format!("{who} is offline; set address {}", words.address(address)),
            "If it is running, compare the address with `rclinc id --addr` there.",
        ),
        None => warn(
            "members",
            format!("{who} is offline, and no address is set for it"),
            "If it is running, look at the firewalls, or tell where it is with \
             `rclinc peers set-addr`.",
        ),
    }
}

/// Nothing here claims that a firewall blocks something, because no system says so.
fn check_firewall(firewall: &Firewall, status: &StatusReport, words: &mut Words) -> Finding {
    let direct = |peer: &PeerReport| peer.path.as_ref().is_some_and(|path| !path.relayed);
    match firewall {
        Firewall::Off => ok("firewall", "the firewall of the system is off"),
        Firewall::Unknown(_) if !status.peers.is_empty() && status.peers.iter().all(direct) => {
            ok("firewall", "lets all members through")
        }
        Firewall::Unknown(says) => {
            let says = match says.as_str() {
                "" => String::new(),
                says => format!("; the system says: {}", words.text(says)),
            };
            warn(
                "firewall",
                format!("cannot be judged from here{says}"),
                "If members do not connect directly, see \"Firewall\" in the README.",
            )
        }
    }
}

fn check_clock(daemon: &Diagnosis) -> Finding {
    // Copying a million texts a second, it would take 290,000 years to get half way.
    const SUSPICIOUS: u64 = u64::MAX / 2;
    let start_over = "See \"Starting over with a new group\" in the README.";
    match daemon.counter {
        u64::MAX => fail(
            "clock",
            "the logical clock is used up, and nothing can be shared any more",
            start_over,
        ),
        SUSPICIOUS.. => warn(
            "clock",
            "the logical clock is close to its end, which does not happen by itself",
            format!("A member may be faulty or malicious. {start_over}"),
        ),
        counter => ok("clock", format!("at {counter}, far from its end")),
    }
}

/// The findings for people.
pub(crate) fn format(findings: &[Finding]) -> String {
    let mut text = String::new();
    for finding in findings {
        let level = finding.level.name();
        text.push_str(&format!(
            "{level:<5} {:<10} {}\n",
            finding.check, finding.text
        ));
        let advice = finding.advice.iter();
        text.extend(advice.map(|advice| format!("{:17}{advice}\n", "")));
    }
    text
}

impl Level {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use rclinc_core::{DeviceName, Pause};

    use super::*;
    use crate::control::{ClipboardReport, RelayReport};

    const NAME: &str = "Büro \"PC\"";
    const HOME: &str = "/home/someone";

    fn id(byte: u8) -> DeviceId {
        DeviceId::from_bytes([byte; 32])
    }

    fn peer(byte: u8, relayed: Option<bool>) -> PeerReport {
        PeerReport {
            id: id(byte),
            name: DeviceName::new(NAME).unwrap(),
            introducer: id(1),
            introducer_revoked: false,
            online: Some(relayed.is_some()),
            path: relayed.map(|relayed| PathReport {
                relayed,
                remote: match relayed {
                    true => "relay.someone.example".to_owned(),
                    false => format!("192.0.2.77:{byte}"),
                },
                rtt: Duration::from_millis(1),
            }),
            address: None,
            version_gap: None,
            about: None,
            kind: Default::default(),
        }
    }

    fn healthy() -> Diagnosis {
        Diagnosis {
            version: "1.0".to_owned(),
            program: None,
            status: StatusReport {
                id: id(1),
                name: DeviceName::new("here").unwrap(),
                group: GroupReport::Member,
                clipboard: Some(ClipboardReport {
                    backend: "gnome".to_owned(),
                    degraded: None,
                }),
                notifications: None,
                members: 2,
                online: 1,
                peers: vec![peer(2, Some(false))],
                history: 0,
                dropped_sensitive: 0,
                dropped_too_large: 0,
                dropped_clock_exhausted: 0,
                unknown_sensitivity: 0,
                ignored: 0,
                direction: Direction::Both,
                pause: None,
                public_blocked: false,
                images: Some(true),
            },
            addresses: vec!["192.0.2.1:7420".parse().unwrap()],
            mdns: true,
            dns: true,
            dns_reached: Some(true),
            relay: true,
            relays: vec![RelayReport {
                url: "https://relay.someone.example/".to_owned(),
                connected: true,
            }],
            extension: Some(Extension::Fits),
            counter: 5,
        }
    }

    fn facts(daemon: DaemonFacts) -> Facts {
        Facts {
            version: "1.0",
            daemon,
            at_login: Some(AtLogin::This("/bin/rclinc".into())),
            key_private: Ok(Some(true)),
            identity: Ok(()),
            control_private: Ok(Some(true)),
            config: Ok(Config::default()),
            firewall: Firewall::Off,
            extension: None,
        }
    }

    fn running(change: impl FnOnce(&mut Diagnosis)) -> Facts {
        let mut daemon = healthy();
        change(&mut daemon);
        facts(DaemonFacts::Running(Box::new(daemon)))
    }

    fn all(facts: &Facts) -> Vec<Finding> {
        examine(facts, &mut Words::new(false, None))
    }

    /// The findings of one check: levels and all their texts.
    fn look(facts: &Facts, check: &str) -> (Vec<Level>, String) {
        let mut findings = all(facts);
        findings.retain(|finding| finding.check == check);
        for finding in &findings {
            let has_advice = finding.advice.is_some();
            assert_eq!(has_advice, finding.level > Level::Ok, "{finding:?}");
        }
        let levels = findings.iter().map(|finding| finding.level).collect();
        (levels, format(&findings))
    }

    fn expect(facts: &Facts, check: &str, level: Level, part: &str) {
        let (levels, text) = look(facts, check);
        assert_eq!(levels, [level], "{text}");
        assert!(text.contains(part), "{part}: {text}");
    }

    use Level::{Fail, Ok as Good, Warn};

    #[test]
    fn a_healthy_device_has_nothing_to_complain_about() {
        let findings = all(&running(|_| {}));
        assert!(findings.iter().all(|it| it.level == Good), "{findings:?}");
        let checks: Vec<_> = findings.iter().map(|finding| finding.check).collect();
        let expected = [
            "version",
            "daemon",
            "key",
            "control",
            "settings",
            "clipboard",
            "extension",
            "sync",
            "network",
            "dns",
            "members",
            "firewall",
            "clock",
        ];
        assert_eq!(checks, expected);
    }

    #[test]
    fn versions_are_compared() {
        expect(&running(|_| {}), "version", Good, "the same as the daemon");
        let other = running(|daemon| daemon.version = "0.9".to_owned());
        expect(&other, "version", Warn, "the daemon is 0.9");
        let unclear = facts(DaemonFacts::Unclear("no idea".to_owned()));
        expect(&unclear, "version", Warn, "not known");
    }

    /// Neither the daemon nor the computer has to be restarted then: the same would come back.
    #[test]
    fn a_daemon_of_another_copy_is_to_be_updated_or_replaced() {
        let other = |daemon| Facts {
            at_login: Some(AtLogin::Other(format!("{HOME}/bin/rclinc").into())),
            ..facts(daemon)
        };
        let mut old = healthy();
        old.version = "0.9".to_owned();
        for (daemon, checks) in [
            (DaemonFacts::Running(Box::new(old)), &["version"][..]),
            (
                DaemonFacts::Unclear("silence".to_owned()),
                &["version", "daemon"],
            ),
        ] {
            let other = other(daemon.clone());
            for check in checks {
                let (_, text) = look(&other, check);
                assert!(text.contains("service install --replace"), "{text}");
                assert!(text.contains("/home/someone/bin/rclinc"), "{text}");
                let (_, own) = look(&facts(daemon.clone()), check);
                assert!(
                    own.contains("Restart") && !own.contains("--replace"),
                    "{own}"
                );
            }
            let mut words = Words::new(true, Some(Path::new(HOME)));
            let text = format(&examine(&other, &mut words));
            assert!(text.contains("<home>/bin/rclinc") && !text.contains(HOME));
        }
        // The same version does no harm.
        let same = other(DaemonFacts::Running(Box::new(healthy())));
        expect(&same, "version", Good, "the same as the daemon");
    }

    #[test]
    fn a_missing_daemon_is_pointed_out_and_the_rest_is_still_checked() {
        let mut facts = facts(DaemonFacts::NotRunning);
        facts.control_private = Ok(None);
        expect(&facts, "daemon", Fail, "NOT RUNNING");
        expect(&facts, "daemon", Fail, "There is a service");
        let findings = all(&facts);
        let checks: Vec<_> = findings.iter().map(|finding| finding.check).collect();
        assert_eq!(checks, ["version", "daemon", "key", "settings"]);
        facts.at_login = Some(AtLogin::Nothing);
        expect(&facts, "daemon", Fail, "service install");

        let mut facts = running(|_| {});
        expect(&facts, "daemon", Good, "starts at login");
        facts.at_login = Some(AtLogin::Nothing);
        expect(&facts, "daemon", Warn, "does not start at login");
        facts.at_login = None;
        expect(&facts, "daemon", Good, "could not be found out");
        facts.daemon = DaemonFacts::Unclear("silence".to_owned());
        expect(&facts, "daemon", Fail, "silence");
    }

    #[test]
    fn files_must_be_private() {
        let mut facts = running(|_| {});
        for (private, level) in [
            (Ok(Some(true)), Good),
            (Ok(None), Warn),
            (Ok(Some(false)), Fail),
            (Err("denied".to_owned()), Fail),
        ] {
            facts.key_private = private;
            expect(&facts, "key", level, "");
        }
        for (private, level) in [
            (Ok(Some(true)), Good),
            (Err("denied".to_owned()), Warn),
            (Ok(Some(false)), Fail),
        ] {
            facts.control_private = private;
            expect(&facts, "control", level, "");
        }
    }

    #[test]
    fn mistakes_in_the_settings_are_failures() {
        let mut facts = running(|_| {});
        expect(&facts, "settings", Good, "no mistakes");
        facts.config = Err("mistake in config.toml".to_owned());
        expect(&facts, "settings", Fail, "mistake in");
        facts.config = Ok(Config::parse("relay.mode = \"custom\"").unwrap());
        expect(&facts, "settings", Fail, "relay.urls is empty");
        for changed in [
            "discovery.dns = false",
            "discovery.mdns = false",
            "relay.mode = \"disabled\"",
            "sync.direction = \"send-only\"",
        ] {
            facts.config = Ok(Config::parse(changed).unwrap());
            expect(&facts, "settings", Warn, "has changed since");
        }
        facts.daemon = DaemonFacts::NotRunning;
        expect(&facts, "settings", Good, "no mistakes");
    }

    #[test]
    fn the_clipboard_is_judged_by_its_backend() {
        let with = |name: &str, problem: Option<&str>, unknown| {
            running(|daemon| {
                daemon.extension = None;
                daemon.status.unknown_sensitivity = unknown;
                daemon.status.clipboard = Some(ClipboardReport {
                    backend: name.to_owned(),
                    degraded: problem.map(str::to_owned),
                });
            })
        };
        expect(&with("x11", None, 0), "clipboard", Good, "x11 works");
        expect(&with("x11", None, 3), "clipboard", Warn, "3 shared texts");
        expect(&with("x11", Some("slow"), 0), "clipboard", Warn, "slow");
        expect(&with("none", None, 0), "clipboard", Warn, "turned off");
        expect(
            &with("none", Some("no display"), 0),
            "clipboard",
            Fail,
            "no display",
        );
        assert!(look(&with("x11", None, 0), "extension").0.is_empty());
    }

    #[test]
    fn the_extension_must_answer_and_fit() {
        let with = |extension| running(|daemon| daemon.extension = Some(extension));
        expect(&with(Extension::Fits), "extension", Good, "fits");
        expect(&with(Extension::Older), "extension", Warn, "older");
        expect(&with(Extension::Newer), "extension", Warn, "newer");
        let silent = running(|daemon| {
            let clipboard = daemon.status.clipboard.as_mut().unwrap();
            clipboard.degraded = Some("no answer".to_owned());
        });
        expect(&silent, "extension", Fail, "does not answer");
    }

    #[test]
    fn it_is_told_why_the_extension_does_not_work_and_where_it_is() {
        use rclinc_clipboard::extension::Obstacle;
        let at = |directory: &str| PathBuf::from(format!("{directory}/rclinc@localhost"));
        let home = format!("{HOME}/.local/share/gnome-shell/extensions");
        let (old, new) = (at(&home), at("/usr/share/gnome-shell/extensions"));
        let covered = |obstacle| Condition::Covered {
            path: old.clone(),
            obstacle,
        };
        let off = |all| Condition::Off {
            path: new.clone(),
            all,
        };
        let failing = Condition::Fails {
            path: new.clone(),
            reason: "TypeError".to_owned(),
        };
        let (of_user, of_system) = (Some(&old), Some(&new));
        for (condition, level, path, parts) in [
            (
                Condition::NeedsLogin { path: new.clone() },
                Warn,
                of_system,
                &["only looks for at login", "Log out and in again"][..],
            ),
            (
                covered(None),
                Warn,
                of_user,
                &["instead of the new one", "Remove it", "does not help"],
            ),
            (
                covered(Some(Obstacle::Link)),
                Warn,
                of_user,
                &["instead of the new one", "does not remove it", "link"],
            ),
            (
                off(false),
                Fail,
                of_system,
                &["is turned off", "gnome-extensions enable"],
            ),
            (
                off(true),
                Fail,
                of_system,
                &["all extensions", "disable-user-extensions"],
            ),
            (
                Condition::Missing { old: None },
                Fail,
                None,
                &["not installed"],
            ),
            (
                Condition::Missing {
                    old: Some(old.clone()),
                },
                Fail,
                of_user,
                &["too old"],
            ),
            (failing, Fail, of_system, &["does not work: TypeError"]),
        ] {
            // What the daemon says differs: the last one it has met, or another clipboard.
            let silent = running(|daemon| {
                let clipboard = daemon.status.clipboard.as_mut().unwrap();
                clipboard.degraded = Some("gnome: not running".to_owned());
                daemon.extension = None;
            });
            let older = running(|daemon| daemon.extension = Some(Extension::Older));
            for facts in [silent, older] {
                assert!(needs_extension(&facts.daemon));
                let facts = Facts {
                    extension: Some(condition.clone()),
                    ..facts
                };
                let (levels, text) = look(&facts, "extension");
                assert_eq!(levels, [level], "{text}");
                for part in parts {
                    assert!(text.contains(part), "{part}: {text}");
                }
                if let Some(path) = path {
                    assert!(text.contains(&path.display().to_string()), "{text}");
                }
                let mut words = Words::new(true, Some(Path::new(HOME)));
                let text = format(&examine(&facts, &mut words));
                assert!(!text.contains(HOME), "{text}");
            }
        }
        // It works, so what the daemon says counts.
        let works = Facts {
            extension: Some(Condition::Works),
            ..running(|daemon| daemon.extension = Some(Extension::Fits))
        };
        expect(&works, "extension", Good, "fits");
    }

    #[test]
    fn other_clipboards_need_no_extension() {
        let with = |degraded: Option<&str>| {
            running(|daemon| {
                let clipboard = daemon.status.clipboard.as_mut().unwrap();
                clipboard.degraded = degraded.map(str::to_owned);
                daemon.extension = None;
            })
        };
        for degraded in [None, Some("data-control: no protocol")] {
            assert!(!needs_extension(&with(degraded).daemon));
        }
        assert!(!needs_extension(&DaemonFacts::NotRunning));
    }

    #[test]
    fn a_pause_or_a_single_direction_is_a_warning() {
        let with = |direction, pause| {
            running(|daemon| {
                daemon.status.direction = direction;
                daemon.status.pause = pause;
            })
        };
        let pause = Some(Pause { until: None });
        expect(
            &with(Direction::Both, None),
            "sync",
            Good,
            "sent and received",
        );
        expect(&with(Direction::Both, pause), "sync", Warn, "paused");
        expect(&with(Direction::SendOnly, None), "sync", Warn, "only sent");
        expect(
            &with(Direction::ReceiveOnly, None),
            "sync",
            Warn,
            "only received",
        );
    }

    #[test]
    fn the_network_needs_an_address_and_the_relay_that_is_wanted() {
        let mut facts = running(|_| {});
        expect(
            &facts,
            "network",
            Good,
            "192.0.2.1:7420; mDNS on, DNS on, relay conn",
        );
        for silent in [true, false] {
            let facts = running(|daemon| {
                daemon.relays[0].connected = false;
                if silent {
                    daemon.relays.clear();
                }
            });
            expect(&facts, "network", Warn, "relay NOT CONNECTED");
            expect(&facts, "network", Warn, "ask its IT department");
        }
        let quiet = |daemon: &mut Diagnosis| {
            (daemon.mdns, daemon.dns, daemon.relay) = (false, false, false);
            daemon.relays.clear();
        };
        facts = running(quiet);
        // What counts is what the daemon does, not what the file says by now.
        expect(&facts, "network", Good, "mDNS off, DNS off, relay off");
        facts.config = Err("mistake".to_owned());
        expect(&facts, "network", Good, "mDNS off, DNS off, relay off");
        let nowhere = running(|daemon| daemon.addresses.clear());
        expect(&nowhere, "network", Fail, "no address");
    }

    #[test]
    fn the_public_dns_service_has_to_be_reached_if_it_is_used() {
        let with =
            |dns, reached| running(|daemon| (daemon.dns, daemon.dns_reached) = (dns, reached));
        expect(&with(true, Some(true)), "dns", Good, "is registered");
        expect(&with(true, None), "dns", Good, "not known yet");
        expect(&with(false, None), "dns", Good, "is not used");
        let blocked = with(true, Some(false));
        let (_, text) = look(&blocked, "dns");
        // In this order.
        let mut rest = text.as_str();
        for part in [
            "CANNOT REACH the public DNS service",
            "firewall or security software",
            "same local network still find each other",
            "in other networks may not find this one",
            "`discovery.dns` and the relay",
            "relay of your own",
            "`rclinc peers set-addr`",
            "ask its IT department",
        ] {
            let at = rest.find(part);
            assert!(at.is_some(), "{part}: {text}");
            rest = &rest[at.unwrap()..];
        }
        expect(&blocked, "dns", Warn, "");

        // Neither is wanted, so neither is missed.
        let quiet = running(|daemon| {
            (daemon.dns, daemon.dns_reached, daemon.relay) = (false, None, false);
            daemon.relays.clear();
        });
        for check in ["network", "dns"] {
            expect(&quiet, check, Good, "");
        }
    }

    #[test]
    fn every_member_is_judged() {
        let facts = running(|daemon| {
            let mut hinted = peer(5, None);
            hinted.address = Some("192.0.2.5:1".parse().unwrap());
            let online = [peer(2, Some(false)), peer(3, Some(true))];
            daemon.status.peers = [&online[..], &[peer(4, None), hinted]].concat();
        });
        let (levels, text) = look(&facts, "members");
        assert_eq!(levels, [Good, Good, Warn, Warn]);
        for part in [
            "is connected directly, 192.0.2.77:2\n",
            "is connected through a relay, relay.someone.example\n",
            "is offline, and no address is set",
            "is offline; set address 192.0.2.5:1",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        for (gap, address, words) in [
            (VersionGap::Newer, None, "uses a newer version of rclinc"),
            (VersionGap::Other, None, "uses another version of rclinc"),
            (
                VersionGap::Other,
                Some("192.0.2.5:1".parse().unwrap()),
                "compare 192.0.2.5:1",
            ),
        ] {
            let facts = running(|daemon| {
                let version_gap = Some(gap);
                daemon.status.peers = vec![PeerReport {
                    version_gap,
                    address,
                    ..peer(2, None)
                }];
            });
            expect(&facts, "members", Fail, words);
            expect(
                &facts,
                "members",
                Fail,
                "Install the newest version on all devices.",
            );
        }
        for (group, level) in [
            (GroupReport::Member, Warn),
            (GroupReport::None, Warn),
            (GroupReport::Joining(id(2)), Warn),
            (GroupReport::Revoked, Fail),
        ] {
            let facts = running(|daemon| {
                daemon.status.group = group;
                daemon.status.peers.clear();
            });
            expect(&facts, "members", level, "");
        }
    }

    #[test]
    fn a_firewall_is_only_judged_by_what_works() {
        let with = |firewall, relayed| {
            let mut facts = running(|daemon| daemon.status.peers = vec![peer(2, relayed)]);
            facts.firewall = firewall;
            facts
        };
        let unknown = |says: &str| Firewall::Unknown(says.to_owned());
        expect(&with(Firewall::Off, None), "firewall", Good, "is off");
        expect(
            &with(unknown("on"), Some(false)),
            "firewall",
            Good,
            "all members",
        );
        expect(
            &with(unknown("on"), Some(true)),
            "firewall",
            Warn,
            "says: on",
        );
        expect(
            &with(unknown(""), None),
            "firewall",
            Warn,
            "cannot be judged",
        );
    }

    #[test]
    fn the_clock_must_not_run_out() {
        let with = |counter| running(|daemon| daemon.counter = counter);
        expect(&with(1 << 40), "clock", Good, "far from its end");
        expect(&with(u64::MAX - 1), "clock", Warn, "close to its end");
        expect(&with(u64::MAX), "clock", Fail, "used up");
    }

    /// Errors about the settings quote them, and a mistake is a good reason to ask others.
    #[test]
    fn redacted_mistakes_in_the_settings_identify_nobody() {
        let mut facts = running(|_| {});
        for (line, secret) in [
            ("network.bind = \"192.168.1.5:74200\"", "192.168"),
            ("network.bind = \"[fe80::1%en0]:7420\"", "fe80"),
            ("relay.urls = \"https://relay.alice.example\"", "alice"),
            ("name = \"Alice's MacBook\"", "Alice"),
            ("\"at line 7, column alice\" = 1", "alice"),
            (
                "relay = { mode = \"custom\", urls = [\"http://alice.example\"] }",
                "alice",
            ),
        ] {
            let config = Config::parse(line);
            facts.config = config.map_err(|error| format!("mistake in {HOME}/x: {error}"));
            expect(&facts, "settings", Fail, secret);
            let mut words = Words::new(true, Some(Path::new(HOME)));
            let finding = check_settings(&facts, &words);
            assert_eq!(finding.level, Fail);
            let text = format(&examine(&facts, &mut words));
            assert!(!text.contains(secret), "{text}");
            let place = ["at line 1, column ", "`[relay]`"];
            assert!(place.iter().any(|place| text.contains(place)), "{text}");
        }
    }

    #[test]
    fn addresses_with_something_behind_them_are_replaced() {
        let mut words = Words::new(true, None);
        let text =
            words.text("192.168.1.5:74200 192.168.1.5:port [fe80::1%en0]:7 fe80::1%en0, 1:2");
        let expected = "<address-1>:74200 <address-1>:port <address-2>:7 <address-2>, 1:2";
        assert_eq!(text, expected);
    }

    #[test]
    fn redacted_findings_identify_nobody() {
        let mut facts = running(|daemon| {
            daemon.addresses.push("[2001:db8::7]:7420".parse().unwrap());
            let (mut near, mut far) = (peer(3, None), peer(4, None));
            near.address = Some("192.0.2.1:9999".parse().unwrap());
            far.address = Some("[2001:db8::7]:1".parse().unwrap());
            daemon.status.peers = vec![near, far, peer(3, Some(true)), peer(3, Some(false))];
            let clipboard = daemon.status.clipboard.as_mut().unwrap();
            clipboard.degraded = Some(format!(
                "cannot open {HOME}/x: refused by 192.0.2.1:80, 2001:db8::7. ({})",
                id(3)
            ));
        });
        facts.firewall = Firewall::Unknown(format!("allowed ({HOME}/bin/rclinc)"));
        facts.config = Err(format!("cannot read {HOME}/config.toml"));
        let open = format(&all(&facts));
        let mut words = Words::new(true, Some(Path::new(HOME)));
        let redacted = format(&examine(&facts, &mut words));
        for secret in [
            NAME,
            "192.0.2.1",
            "2001:db8",
            "someone",
            "192.0.2.77",
            &id(3).short(),
            &id(4).short(),
        ] {
            assert!(open.contains(secret), "{secret}: {open}");
            assert!(!redacted.contains(secret), "{secret}: {redacted}");
        }
        // The same thing always has the same name, wherever it appears.
        for (part, count) in [
            (
                "<name-1> (<device-1>) is offline; set address <address-1>:9999",
                1,
            ),
            (
                "<name-1> (<device-2>) is offline; set address <address-2>:1",
                1,
            ),
            ("listening on <address-1>:7420, <address-2>:7420", 1),
            ("by <address-1>:80, <address-2>. (<device-1>)", 1),
            ("<device-1>", 4),
            ("<name-1>", 4),
            ("connected directly, <address-3>:3", 1),
            ("connected through a relay, <relay-1>", 1),
            ("<home>/", 2),
            ("connected to <relay-1>", 1),
        ] {
            assert_eq!(redacted.matches(part).count(), count, "{part}: {redacted}");
        }
    }
}
