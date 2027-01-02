//! Reports in the format described in `docs/JSON.md`, for programs.

use std::time::Duration;

use rclinc_core::{Direction, Pause, VersionGap};
use rclinc_update::{DOWNLOADS, Version};
use serde_json::{Value, json};

use crate::control::{
    AboutReport, GroupReport, HistoryReport, ImageReport, ImageState, LoggedEvent, NotifyReport,
    PeerReport, Response, StatusReport,
};

use crate::{doctor::Finding, service::AtLogin};

/// Goes up when a field disappears or changes its name or meaning.
const SCHEMA: u32 = 1;

/// Turns an answer into one JSON object. Returns `None` for answers that have none.
pub(crate) fn from_response(response: &Response) -> Option<Value> {
    let mut object = match response {
        Response::Status(report) => status(report),
        Response::Peers(peers) => json!({ "peers": list(peers, peer) }),
        Response::History(entries) => {
            let entries: Vec<_> = (1..).zip(entries).map(entry).collect();
            json!({ "entries": entries })
        }
        Response::Events(events) => json!({ "events": list(events, event) }),
        _ => return None,
    };
    object["schema"] = SCHEMA.into();
    Some(object)
}

/// The results of `rclinc doctor`.
pub(crate) fn from_findings(findings: &[Finding]) -> Value {
    let check = |finding: &Finding| {
        json!({
            "check": finding.check,
            "level": finding.level.name(),
            "text": finding.text,
            "advice": finding.advice,
        })
    };
    json!({ "schema": SCHEMA, "checks": list(findings, check) })
}

/// Answer to `rclinc check-update`.
pub(crate) fn update(current: Version, latest: Option<Version>) -> Value {
    json!({
        "schema": SCHEMA,
        "current": current.to_string(),
        "latest": latest.map(|version| version.to_string()),
        "update_available": latest.is_some_and(|latest| latest > current),
        "download": DOWNLOADS,
    })
}

/// Answer to `rclinc service status`.
pub(crate) fn service(at_login: &AtLogin, running: bool) -> Value {
    let installed = *at_login != AtLogin::Nothing;
    let mut service = json!({ "schema": SCHEMA, "installed": installed, "running": running });
    if let AtLogin::This(program) | AtLogin::Other(program) = at_login {
        service["starts"] = json!(program.display().to_string());
        service["starts_this_program"] = json!(matches!(at_login, AtLogin::This(_)));
    }
    service
}

fn list<T>(items: &[T], convert: impl Fn(&T) -> Value) -> Vec<Value> {
    items.iter().map(convert).collect()
}

fn milliseconds(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

fn status(report: &StatusReport) -> Value {
    let (group, joining_through) = match report.group {
        GroupReport::None => ("none", None),
        GroupReport::Joining(sponsor) => ("joining", Some(sponsor.to_string())),
        GroupReport::Member => ("member", None),
        GroupReport::Revoked => ("revoked", None),
    };
    let clipboard = report.clipboard.as_ref();
    let clipboard = clipboard
        .map(|clipboard| json!({ "backend": clipboard.backend, "problem": clipboard.degraded }));
    let notifications = report.notifications.as_ref().map(|report| {
        let (state, problem) = match report {
            NotifyReport::On => ("on", None),
            NotifyReport::Off => ("off", None),
            NotifyReport::Unsupported => ("unsupported", None),
            NotifyReport::Degraded(reason) => ("degraded", Some(reason)),
        };
        json!({ "state": state, "problem": problem })
    });
    let mut object = json!({
        "id": report.id.to_string(),
        "name": report.name.as_str(),
        "daemon_running": clipboard.is_some(),
        "group": group,
        "joining_through": joining_through,
        "members": report.members,
        "online": report.online,
        "peers": list(&report.peers, peer),
        "clipboard": clipboard,
        "notifications": notifications,
        "direction": match report.direction {
            Direction::Both => "both",
            Direction::SendOnly => "send-only",
            Direction::ReceiveOnly => "receive-only",
        },
        "paused": report.pause.is_some(),
        "paused_until_ms": report.pause.and_then(|Pause { until }| until),
        "history_length": report.history,
        "dropped_sensitive": report.dropped_sensitive,
        "dropped_too_large": report.dropped_too_large,
        "dropped_clock_exhausted": report.dropped_clock_exhausted,
        "ignored": report.ignored,
        "unknown_sensitivity": report.unknown_sensitivity,
    });
    if let Some(images) = report.images {
        object["images"] = images.into();
    }
    object
}

fn peer(peer: &PeerReport) -> Value {
    let path = peer.path.as_ref();
    let mut object = json!({
        "id": peer.id.to_string(),
        "name": peer.name.as_str(),
        "introducer": peer.introducer.to_string(),
        "introducer_revoked": peer.introducer_revoked,
        "this_device": peer.online.is_none(),
        "online": peer.online,
        "path": path.map(|path| if path.relayed { "relay" } else { "direct" }),
        "path_address": path.map(|path| &path.remote),
        "rtt_ms": path.map(|path| milliseconds(path.rtt)),
        "address": peer.address.map(|address| address.to_string()),
        "other_version": peer.version_gap.map(|gap| match gap {
            VersionGap::Other => "unknown",
            VersionGap::Newer => "newer",
        }),
    });
    if let Some(about) = &peer.about {
        object["about"] = self::about(about);
    }
    object
}

fn about(about: &AboutReport) -> Value {
    json!({
        "protocol": about.protocol,
        "version": about.version,
        "receives_images": about.images,
    })
}

fn image(image: ImageReport) -> Value {
    let (state, percent) = match image.state {
        ImageState::Here => ("here", None),
        ImageState::Fetching { percent } => ("fetching", Some(percent)),
        ImageState::Available => ("available", None),
        ImageState::Unavailable => ("unavailable", None),
    };
    json!({
        "format": "png",
        "width": image.width,
        "height": image.height,
        "state": state,
        "percent": percent,
    })
}

fn entry((number, entry): (usize, &HistoryReport)) -> Value {
    let mut object = json!({
        "number": number,
        "counter": entry.ts.counter,
        "device": entry.ts.device.to_string(),
        "origin": entry.origin,
        "length": entry.length,
        "hash": entry.hash,
    });
    if let Some(text) = &entry.text {
        object["text"] = text.as_str().into();
    }
    if let Some(image) = entry.image {
        object["image"] = self::image(image);
    }
    object
}

fn event(event: &LoggedEvent) -> Value {
    json!({
        "time_ms": event.time.saturating_mul(1000),
        "severity": if event.warning { "warning" } else { "info" },
        "text": event.text,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rclinc_core::{ClipText, DeviceId, DeviceName, LamportTs};

    use super::*;
    use crate::{
        control::{ClipboardReport, PathReport},
        doctor::Level,
    };

    /// What a program reads: printed and parsed again.
    fn read_back(response: &Response) -> Value {
        let printed = from_response(response).unwrap().to_string();
        assert_eq!(printed.lines().count(), 1);
        let value: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(value["schema"], 1);
        value
    }

    fn id(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 32])
    }

    fn peers() -> Vec<PeerReport> {
        let peer = |n, online, path| PeerReport {
            id: id(n),
            name: DeviceName::new(format!("device \"{n}\"")).unwrap(),
            introducer: id(1),
            introducer_revoked: n == 3,
            online,
            path,
            address: (n == 2).then(|| "192.0.2.7:7420".parse().unwrap()),
            version_gap: (n == 4).then_some(VersionGap::Newer),
            about: None,
            kind: Default::default(),
        };
        let path = |relayed, micros| PathReport {
            relayed,
            remote: if relayed {
                "relay.example"
            } else {
                "192.0.2.9:7420"
            }
            .to_owned(),
            rtt: Duration::from_micros(micros),
        };
        vec![
            peer(1, None, None),
            peer(2, Some(true), Some(path(false, 1_900))),
            peer(3, Some(true), Some(path(true, 85_000))),
            peer(4, Some(false), None),
        ]
    }

    fn report() -> StatusReport {
        StatusReport {
            id: id(1),
            name: DeviceName::new("here").unwrap(),
            group: GroupReport::Member,
            clipboard: Some(ClipboardReport {
                backend: "x11".to_owned(),
                degraded: Some("no display".to_owned()),
            }),
            notifications: Some(NotifyReport::Degraded("no bus".to_owned())),
            members: 4,
            online: 2,
            peers: peers().split_off(1),
            history: 3,
            dropped_sensitive: 11,
            dropped_too_large: 12,
            dropped_clock_exhausted: 13,
            unknown_sensitivity: 14,
            ignored: 15,
            direction: Direction::SendOnly,
            pause: Some(Pause { until: Some(16) }),
            public_blocked: false,
            images: None,
        }
    }

    fn history(show: bool) -> Vec<HistoryReport> {
        vec![HistoryReport {
            ts: LamportTs {
                counter: 7,
                device: id(1),
            },
            origin: "here".to_owned(),
            length: 5,
            hash: "0123abcd".to_owned(),
            text: show.then(|| ClipText::new("a\n\"\u{1b}")),
            image: None,
        }]
    }

    fn image_in(state: ImageState) -> HistoryReport {
        HistoryReport {
            image: Some(ImageReport {
                width: 1920,
                height: 1080,
                state,
            }),
            ..history(false).remove(0)
        }
    }

    /// A member with version 2 of the sync protocol.
    fn talkative() -> PeerReport {
        PeerReport {
            about: Some(AboutReport {
                protocol: 2,
                version: Some("0.2.0".to_owned()),
                images: true,
            }),
            ..peers().remove(1)
        }
    }

    #[test]
    fn what_is_new_with_images_is_only_there_if_it_applies() {
        let peers = read_back(&Response::Peers(vec![talkative()]));
        let about = json!({ "protocol": 2, "version": "0.2.0", "receives_images": true });
        assert_eq!(peers["peers"][0]["about"], about);
        let status = |images| {
            let report = StatusReport { images, ..report() };
            read_back(&Response::Status(Box::new(report)))
        };
        assert_eq!(status(Some(false))["images"], json!(false));
        assert_eq!(status(None).get("images"), None);

        for (state, word, percent) in [
            (ImageState::Here, "here", Value::Null),
            (ImageState::Fetching { percent: 45 }, "fetching", 45.into()),
            (ImageState::Available, "available", Value::Null),
            (ImageState::Unavailable, "unavailable", Value::Null),
        ] {
            let history = read_back(&Response::History(vec![image_in(state)]));
            let expected = json!({
                "format": "png",
                "width": 1920,
                "height": 1080,
                "state": word,
                "percent": percent,
            });
            assert_eq!(history["entries"][0]["image"], expected);
        }
    }

    fn events() -> Vec<LoggedEvent> {
        let event = |time, warning| LoggedEvent {
            time,
            warning,
            text: "x".to_owned(),
            kind: rclinc_client::EventKind::ClockExhausted,
            number: 0,
        };
        vec![event(5, true), event(6, false)]
    }

    #[test]
    fn a_status_can_be_read_back() {
        let status = read_back(&Response::Status(Box::new(report())));
        let expected = json!({
            "schema": 1,
            "id": id(1).to_string(),
            "name": "here",
            "daemon_running": true,
            "group": "member",
            "joining_through": null,
            "members": 4,
            "online": 2,
            "peers": read_back(&Response::Peers(report().peers))["peers"],
            "clipboard": { "backend": "x11", "problem": "no display" },
            "notifications": { "state": "degraded", "problem": "no bus" },
            "direction": "send-only",
            "paused": true,
            "paused_until_ms": 16,
            "history_length": 3,
            "dropped_sensitive": 11,
            "dropped_too_large": 12,
            "dropped_clock_exhausted": 13,
            "unknown_sensitivity": 14,
            "ignored": 15,
        });
        assert_eq!(status, expected);
    }

    #[test]
    fn every_state_has_its_own_word() {
        let mut report = report();
        report.clipboard = None;
        report.pause = None;
        for (group, word, through) in [
            (GroupReport::None, "none", Value::Null),
            (
                GroupReport::Joining(id(9)),
                "joining",
                id(9).to_string().into(),
            ),
            (GroupReport::Revoked, "revoked", Value::Null),
        ] {
            report.group = group;
            let status = read_back(&Response::Status(Box::new(report.clone())));
            assert_eq!(status["group"], word);
            assert_eq!(status["joining_through"], through);
            assert_eq!(status["daemon_running"], false);
            assert_eq!(status["clipboard"], Value::Null);
            assert_eq!(status["paused"], false);
            assert_eq!(status["paused_until_ms"], Value::Null);
        }
        for (notifications, word) in [
            (NotifyReport::On, "on"),
            (NotifyReport::Off, "off"),
            (NotifyReport::Unsupported, "unsupported"),
        ] {
            report.notifications = Some(notifications);
            let status = read_back(&Response::Status(Box::new(report.clone())));
            let expected = json!({ "state": word, "problem": null });
            assert_eq!(status["notifications"], expected);
        }
        report.pause = Some(Pause { until: None });
        for (direction, word) in [
            (Direction::Both, "both"),
            (Direction::ReceiveOnly, "receive-only"),
        ] {
            report.direction = direction;
            let status = read_back(&Response::Status(Box::new(report.clone())));
            assert_eq!(status["direction"], word);
            assert_eq!(status["paused"], true);
            assert_eq!(status["paused_until_ms"], Value::Null);
        }
    }

    #[test]
    fn members_can_be_read_back() {
        let value = read_back(&Response::Peers(peers()));
        let peers = value["peers"].as_array().unwrap();
        let expected = json!({
            "id": id(2).to_string(),
            "name": "device \"2\"",
            "introducer": id(1).to_string(),
            "introducer_revoked": false,
            "this_device": false,
            "online": true,
            "path": "direct",
            "path_address": "192.0.2.9:7420",
            "rtt_ms": 1,
            "address": "192.0.2.7:7420",
            "other_version": null,
        });
        assert_eq!(peers[1], expected);
        assert_eq!(
            (&peers[0]["this_device"], &peers[0]["online"]),
            (&json!(true), &Value::Null)
        );
        assert_eq!(
            (&peers[2]["path"], &peers[2]["rtt_ms"]),
            (&json!("relay"), &json!(85))
        );
        assert_eq!(peers[2]["introducer_revoked"], true);
        assert_eq!(
            (&peers[3]["online"], &peers[3]["path"]),
            (&json!(false), &Value::Null)
        );
        assert_eq!(peers[3]["other_version"], "newer");
        let other = PeerReport {
            version_gap: Some(VersionGap::Other),
            ..self::peers().remove(3)
        };
        assert_eq!(peer(&other)["other_version"], "unknown");
    }

    #[test]
    fn history_and_events_can_be_read_back() {
        let mut expected = json!({
            "number": 1,
            "counter": 7,
            "device": id(1).to_string(),
            "origin": "here",
            "length": 5,
            "hash": "0123abcd",
        });
        let without = read_back(&Response::History(history(false)));
        assert_eq!(without["entries"], json!([expected]));
        expected["text"] = "a\n\"\u{1b}".into();
        let with = read_back(&Response::History(history(true)));
        assert_eq!(with["entries"], json!([expected]));

        let events = read_back(&Response::Events(events()));
        let expected = json!([
            { "time_ms": 5000, "severity": "warning", "text": "x" },
            { "time_ms": 6000, "severity": "info", "text": "x" },
        ]);
        assert_eq!(events["events"], expected);
        assert_eq!(from_response(&Response::Done), None);
    }

    fn names(value: &Value, found: &mut BTreeSet<String>) {
        match value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    found.insert(name.clone());
                    names(value, found);
                }
            }
            Value::Array(values) => values.iter().for_each(|value| names(value, found)),
            _ => {}
        }
    }

    #[test]
    fn the_document_describes_exactly_these_fields() {
        let mut found = BTreeSet::new();
        for response in [
            Response::Status(Box::new(report())),
            Response::Peers(peers()),
            Response::History(history(true)),
            Response::Events(events()),
            Response::Status(Box::new(StatusReport {
                images: Some(true),
                ..report()
            })),
            Response::Peers(vec![talkative()]),
            Response::History(vec![image_in(ImageState::Here)]),
        ] {
            names(&read_back(&response), &mut found);
        }
        let finding = Finding {
            check: "daemon",
            level: Level::Fail,
            text: "not running".to_owned(),
            advice: Some("start it".to_owned()),
        };
        let findings = from_findings(&[finding]);
        assert_eq!(
            (&findings["schema"], &findings["checks"][0]["level"]),
            (&json!(1), &json!("fail"))
        );
        names(&findings, &mut found);
        let service = service(&AtLogin::Other("/bin/rclinc".into()), false);
        assert_eq!(service["starts_this_program"], json!(false));
        names(&service, &mut found);
        let update = update(Version::own(), None);
        assert_eq!(update["latest"], Value::Null);
        names(&update, &mut found);
        let document = include_str!("../../../docs/JSON.md");
        let rows = document.lines().filter_map(|line| line.strip_prefix("| `"));
        let described: BTreeSet<_> = rows
            .filter_map(|row| row.split_once('`'))
            .map(|(name, _)| name.to_owned())
            .collect();
        assert_eq!(described, found);
    }
}
