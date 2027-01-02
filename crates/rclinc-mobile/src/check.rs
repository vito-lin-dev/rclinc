//! What may keep the app from working: `rclinc doctor` for phones. Nobody has to enter a command
//! here, and nothing in it names a person, a device or an address, so the user can pass it on.

use std::{net::IpAddr, path::Path};

use rclinc_client::{Client, ClientError, Diagnosis, GroupReport, PeerReport, VERSION};
use rclinc_core::Direction;
use rclinc_node::{Config, DataDir};
use rclinc_ui_model::{Check, CheckReport, Grant, Permit};

use crate::{System, clipboard::Behind, system::Facts};

/// Looks at everything.
pub(crate) async fn check(client: &Client, system: &dyn System, behind: Behind) -> CheckReport {
    let facts = system.facts();
    let node = client.diagnose().await;
    let settings = settings(client.data_dir());
    report(&facts, &node, settings.as_ref(), behind)
}

/// The settings, if there is no mistake in them.
fn settings(data_dir: &Path) -> Option<Config> {
    let config = DataDir::read_config(data_dir).ok()?;
    config.network().is_ok().then_some(config)
}

/// "ok" or "warn", and what was found.
type Found = (&'static str, String);

fn ok(text: impl Into<String>) -> Found {
    ("ok", text.into())
}

fn warn(text: impl Into<String>) -> Found {
    ("warn", text.into())
}

fn report(
    facts: &Facts,
    node: &Result<Diagnosis, ClientError>,
    settings: Option<&Config>,
    behind: Behind,
) -> CheckReport {
    let keeps = settings.is_some_and(|config| config.mobile.keep_connected);
    let mut found = vec![
        ("daemon", running(node)),
        ("settings", readable(settings.is_some())),
        ("local_network", permit(facts, Permit::LocalNetwork)),
        ("network", network(facts, node.as_ref().ok())),
        ("camera", camera(facts)),
        ("background", background(facts, keeps)),
        ("notifications", notifications(facts, keeps)),
    ];
    if keeps && facts.model.to_lowercase().starts_with("asus ") {
        // ASUS describes this at https://www.asus.com/support/faq/1054036/. No app can read it.
        found.push((
            "asus",
            ok("see \"Auto-start Manager\" in the system settings"),
        ));
    }
    if let Ok(node) = node {
        found.extend([
            ("key", ok(format!("sealed by the Keystore ({})", facts.key))),
            ("clipboard", clipboard(node, keeps, behind)),
            ("sync", sync(node)),
            ("discovery", discovery(facts, node)),
            ("dns", dns(node)),
        ]);
        found.extend(members(node).into_iter().map(|found| ("members", found)));
        found.push(("clock", clock(node)));
    }
    let lines = found
        .iter()
        .map(|(check, (level, text))| format!("{level:<5} {check:<14} {text}\n"));
    let redacted = about(facts) + &lines.collect::<String>();
    let checks = found.into_iter().map(|(check, (level, text))| Check {
        check: check.to_owned(),
        level: level.to_owned(),
        text,
        advice: None,
    });
    CheckReport {
        checks: checks.collect(),
        redacted,
    }
}

/// What this is and where it runs.
fn about(facts: &Facts) -> String {
    format!(
        "rclinc {VERSION}\nAndroid {} (API {}), {}\nWebView {}\n",
        facts.android, facts.api, facts.model, facts.webview
    )
}

fn running(node: &Result<Diagnosis, ClientError>) -> Found {
    match node {
        Ok(_) => ok("running"),
        // Whoever has started it knows the reason, which is on the page "Recent".
        Err(_) => ("fail", "not running".to_owned()),
    }
}

fn readable(settings: bool) -> Found {
    match settings {
        true => ok("no mistakes"),
        false => ("fail", "there is a mistake in config.toml".to_owned()),
    }
}

fn permit(facts: &Facts, permit: Permit) -> Found {
    match facts.phone.permits.get(&permit) {
        None => ok("this version of Android does not ask"),
        Some(Grant::Given) => ok("allowed"),
        Some(Grant::Open) => warn("not allowed yet"),
        Some(Grant::Refused) => warn("refused, and Android does not ask again"),
    }
}

/// Nobody needs the camera, so it is no problem if the user has not been asked yet.
fn camera(facts: &Facts) -> Found {
    let grant = facts.phone.permits.get(&Permit::Camera);
    match (grant, facts.camera.as_str()) {
        (Some(Grant::Refused), _) => warn("refused, and Android does not ask again"),
        (Some(Grant::Open), _) => ok("not allowed yet, asks when it is needed"),
        (_, "") => ok("allowed, not used since the start"),
        (_, "works") => ok("has worked"),
        (_, problem) => warn(format!("has not worked: {problem}")),
    }
}

/// Whether the phone can receive something while another app is in front.
fn background(facts: &Facts, keeps: bool) -> Found {
    let it = &facts.background;
    let about = format!(
        "{}, used {}",
        if it.unlimited {
            "no limits of the battery"
        } else {
            "the battery is saved"
        },
        if it.bucket.is_empty() {
            "unknown"
        } else {
            &it.bucket
        },
    );
    match (keeps, &it.problem) {
        (false, _) => ok(format!("connected only while it is in front; {about}")),
        (true, _) if it.restricted => warn(format!("the user has forbidden it; {about}")),
        (true, Some(problem)) => warn(format!("Android has refused it: {problem}; {about}")),
        (true, None) if it.kept => ok(format!("stays connected; {about}")),
        (true, None) => warn(format!("is not kept running; {about}")),
    }
}

/// Only those who want to stay connected need them.
fn notifications(facts: &Facts, keeps: bool) -> Found {
    match permit(facts, Permit::Notifications) {
        (_, text) if !keeps => ok(text),
        found => found,
    }
}

fn clipboard(node: &Diagnosis, keeps: bool, behind: Behind) -> Found {
    let behind = match (keeps, behind) {
        (false, _) => "",
        (true, Behind::Unknown) => "; in the background not known yet",
        (true, Behind::Works) => "; in the background as well",
        (true, Behind::Ignored) => "; ignored in the background, so there is a notification",
    };
    match &node.status.clipboard {
        Some(clipboard) => match &clipboard.degraded {
            None => ok(format!("works{behind}")),
            Some(reason) => warn(format!("Android has refused it: {reason}")),
        },
        None => warn("not known"),
    }
}

fn sync(node: &Diagnosis) -> Found {
    if node.status.pause.is_some() {
        return warn("paused");
    }
    match node.status.direction {
        Direction::Both => ok("sends and receives"),
        Direction::SendOnly => warn("only sends"),
        Direction::ReceiveOnly => warn("only receives"),
    }
}

fn network(facts: &Facts, node: Option<&Diagnosis>) -> Found {
    let Some(network) = &facts.network else {
        return ("fail", "there is none".to_owned());
    };
    let mut text = network.kind.clone();
    if network.vpn {
        text += ", through a VPN";
    }
    if network.metered {
        text += ", metered";
    }
    let Some(node) = node else {
        return ok(text);
    };
    let is_near = |ip: IpAddr| match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local(),
    };
    let (near, far): (Vec<IpAddr>, _) = node
        .addresses
        .iter()
        .map(|address| address.ip())
        .partition(|ip| is_near(*ip));
    text += &format!("; {} local and {} other addresses", near.len(), far.len());
    match (node.relay, node.relays.iter().any(|relay| relay.connected)) {
        (false, _) => ok(text + "; relay off"),
        (true, true) => ok(text + "; relay connected"),
        (true, false) => warn(text + "; relay NOT CONNECTED"),
    }
}

/// Whether devices in the same network can be found. That is the part that fails most often on
/// real phones, and nothing depends on it alone.
fn discovery(facts: &Facts, node: &Diagnosis) -> Found {
    let kind = facts.network.as_ref().map(|network| network.kind.as_str());
    match (node.mdns, kind) {
        (false, _) => warn("turned off in the settings"),
        (true, None) => ok("waiting for a network"),
        (true, Some("cellular")) => ok("there is no local network"),
        (true, Some(_)) if facts.listens => ok("looking"),
        (true, Some(_)) => warn("Android does not let this app hear the others"),
    }
}

fn dns(node: &Diagnosis) -> Found {
    match (node.dns, node.dns_reached) {
        (false, _) => ok("not used"),
        (true, Some(true)) => ok("registered"),
        (true, None) => ok("not known yet"),
        (true, Some(false)) => warn("CANNOT BE REACHED"),
    }
}

fn members(node: &Diagnosis) -> Vec<Found> {
    match node.status.group {
        GroupReport::Member if !node.status.peers.is_empty() => {
            let peers = node.status.peers.iter().enumerate();
            peers.map(|(index, peer)| member(index + 1, peer)).collect()
        }
        GroupReport::Member => vec![warn("there is no other device")],
        GroupReport::Joining(_) => vec![warn("waiting for the device that showed the code")],
        GroupReport::None => vec![warn("not set up yet")],
        GroupReport::Revoked => vec![("fail", "this device has been removed".to_owned())],
    }
}

fn member(number: usize, peer: &PeerReport) -> Found {
    if peer.online == Some(true) {
        let way = match &peer.path {
            Some(path) if path.relayed => "through a relay",
            Some(_) => "directly",
            None => "somehow",
        };
        return ok(format!("device {number} is connected {way}"));
    }
    match peer.version_gap {
        Some(_) => warn(format!(
            "device {number} has a version that does not fit this one"
        )),
        None => warn(format!("device {number} is not connected")),
    }
}

fn clock(node: &Diagnosis) -> Found {
    match node.counter > u64::MAX / 2 {
        true => warn("close to its end"),
        false => ok("far from its end"),
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, time::Duration};

    use rclinc_client::{ClipboardReport, PathReport};
    use rclinc_core::DeviceName;
    use rclinc_ui_model::{Language, Phone, Platform, samples::Samples};

    use super::*;
    use crate::system::NetworkFacts;

    fn node() -> Diagnosis {
        let samples = Samples {
            language: Language::English,
            platform: Platform::Android,
            name: DeviceName::new("SecretName").unwrap(),
            texts: Vec::new(),
            reason: "reason".to_owned(),
        };
        let mut node = samples.diagnosis("program");
        node.addresses = vec!["192.168.7.77:1".parse().unwrap()];
        node.status.peers = samples.devices();
        node
    }

    fn facts() -> Facts {
        Facts {
            android: "14".to_owned(),
            api: 34,
            network: Some(NetworkFacts {
                kind: "wifi".to_owned(),
                nameservers: vec!["192.168.7.1:53".parse().unwrap()],
                addresses: vec!["192.168.7.77".to_owned()],
                ..NetworkFacts::default()
            }),
            listens: true,
            ..Facts::default()
        }
    }

    fn look(facts: &Facts, node: &Result<Diagnosis, ClientError>, settings: bool) -> CheckReport {
        let config = settings.then(Config::default);
        report(facts, node, config.as_ref(), Behind::Unknown)
    }

    fn level(report: &CheckReport, check: &str) -> String {
        let found = report.checks.iter().find(|found| found.check == check);
        found.unwrap().level.clone()
    }

    #[test]
    fn a_report_says_nothing_about_who_it_comes_from() {
        let mut node = node();
        node.status.peers[0].online = Some(true);
        node.status.peers[0].path = Some(PathReport {
            remote: "192.168.7.78:2".to_owned(),
            relayed: false,
            rtt: Duration::ZERO,
        });
        let report = look(&facts(), &Ok(node.clone()), true);
        let mut all = report.redacted.clone();
        all.extend(report.checks.iter().map(|check| check.text.as_str()));
        assert!(all.contains("device 1 is connected directly"), "{all}");
        let ids = node.status.peers.iter().map(|peer| peer.id.short());
        let names = node.status.peers.iter().map(|peer| peer.name.to_string());
        for secret in ids
            .chain(names)
            .chain(["192.168".to_owned(), node.status.id.short()])
        {
            assert!(!all.contains(&secret), "{secret} in {all}");
        }
        // And nobody has to type anything.
        assert!(!all.contains('`'), "{all}");
    }

    #[test]
    fn what_the_user_has_not_allowed_is_pointed_out() {
        let mut facts = facts();
        for (grant, expected) in [
            (None, "ok"),
            (Some(Grant::Given), "ok"),
            (Some(Grant::Open), "warn"),
            (Some(Grant::Refused), "warn"),
        ] {
            let permits = grant.map(|grant| (Permit::LocalNetwork, grant));
            let permits: BTreeMap<_, _> = permits.into_iter().collect();
            facts.phone = Phone {
                permits,
                ..Phone::default()
            };
            let report = look(&facts, &Ok(node()), true);
            assert_eq!(level(&report, "local_network"), expected, "{grant:?}");
        }
    }

    #[test]
    fn a_camera_matters_only_to_those_who_want_to_use_it() {
        let mut facts = facts();
        for (grant, last, expected) in [
            (Grant::Open, "", "ok"),
            (Grant::Given, "", "ok"),
            (Grant::Given, "works", "ok"),
            (Grant::Given, "in use", "warn"),
            (Grant::Refused, "", "warn"),
        ] {
            let permits = [(Permit::Camera, grant)].into();
            facts.phone = Phone {
                permits,
                ..Phone::default()
            };
            facts.camera = last.to_owned();
            let report = look(&facts, &Ok(node()), true);
            assert_eq!(level(&report, "camera"), expected, "{grant:?} {last}");
        }
    }

    #[test]
    fn problems_with_the_network_are_told_apart() {
        let mut facts = facts();
        assert_eq!(level(&look(&facts, &Ok(node()), true), "discovery"), "ok");
        facts.listens = false;
        assert_eq!(level(&look(&facts, &Ok(node()), true), "discovery"), "warn");
        facts.network = None;
        let offline = look(&facts, &Ok(node()), true);
        assert_eq!(level(&offline, "network"), "fail");
        assert_eq!(level(&offline, "discovery"), "ok");
        // Without a node, the rest still says something.
        let stopped = look(&facts, &Err(ClientError::NotRunning), false);
        assert_eq!(level(&stopped, "daemon"), "fail");
        assert_eq!(level(&stopped, "settings"), "fail");
    }

    #[test]
    fn a_clipboard_that_refuses_is_pointed_out() {
        let mut node = node();
        node.status.clipboard = Some(ClipboardReport {
            backend: "android".to_owned(),
            degraded: Some("no".to_owned()),
        });
        let report = look(&facts(), &Ok(node), true);
        assert_eq!(level(&report, "clipboard"), "warn");
    }

    #[test]
    fn staying_connected_is_looked_at_only_if_it_is_wanted() {
        let mut facts = facts();
        let mut config = Config::default();
        let permits = [(Permit::Notifications, Grant::Refused)].into();
        facts.phone = Phone {
            permits,
            ..Phone::default()
        };
        let levels = |facts: &Facts, config: &Config| {
            let report = report(facts, &Ok(node()), Some(config), Behind::Ignored);
            ["background", "notifications", "clipboard"].map(|check| level(&report, check))
        };
        assert_eq!(levels(&facts, &config), ["ok", "ok", "ok"]);
        config.mobile.keep_connected = true;
        assert_eq!(levels(&facts, &config), ["warn", "warn", "ok"]);
        facts.background.kept = true;
        assert_eq!(levels(&facts, &config), ["ok", "warn", "ok"]);
        facts.background.restricted = true;
        assert_eq!(levels(&facts, &config), ["warn", "warn", "ok"]);
    }

    /// Their phones have a switch of their own for what may run in the background.
    #[test]
    fn owners_of_a_phone_from_asus_learn_about_its_switch() {
        let mut config = Config::default();
        let has_hint = |model: &str, config: &Config| {
            let facts = Facts {
                model: model.to_owned(),
                ..facts()
            };
            let report = report(&facts, &Ok(node()), Some(config), Behind::Works);
            report.checks.iter().any(|check| check.check == "asus")
        };
        assert!(!has_hint("asus ASUS_AI2202", &config));
        config.mobile.keep_connected = true;
        assert!(has_hint("asus ASUS_AI2202", &config));
        assert!(!has_hint("Google Pixel 6", &config));
    }
}
