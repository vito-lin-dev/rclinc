//! Every page in every state, with made-up content, for tests and the self-test of the
//! graphical interface.

use std::{net::SocketAddr, time::Duration};

use rclinc_client::{
    AboutReport, ClipboardReport, DeviceLabel, Diagnosis, EventKind, ExtensionReport, GroupReport,
    HistoryReport, ImageReport, ImageState, JoinProblem, LoggedEvent, NotifyReport, PairingReport,
    PathReport, PeerReport, Response, StatusReport, Thumbnail,
};
use rclinc_core::{
    ClipText, ContentHash, DeviceId, DeviceName, Direction, ImageData, Invitation, LamportTs,
    PairingCode, Pause, VersionGap, v2::DeviceKind,
};
use rclinc_update::Problem as NoAnswer;

use crate::{
    Action, Check, CheckReport, Clip, Extension, Failure, Fields, Grant, Input, Language, Loss,
    Model, Outcome, Permit, Phone, Platform, Purpose, Seen, Settings, Step, Surroundings, Tab,
    Trouble, Updates,
};

/// The time in all samples.
pub const NOW: Duration = Duration::from_secs(1_800_000_000);

/// Width, height and the colour in the middle of [`picture`].
pub const PICTURE: (u32, u32, &str) = (64, 48, "#ff0000");

/// A thumbnail. Its bytes are not like those of any other file.
pub fn picture() -> ImageData {
    let (width, height, _) = PICTURE;
    let png = rclinc_image::encode(width, height, false, |y, row| {
        for (x, pixel) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let is_middle = (24..40).contains(&x) && (16..32).contains(&y);
            *pixel = match is_middle {
                true => [255, 0, 0],
                false => [x as u8 * 3, y as u8 * 5, (x as u8).wrapping_mul(y as u8)],
            };
        }
        Ok(())
    });
    // Never fails with this size.
    png.unwrap_or_else(|_| ImageData::new(Vec::new()))
}

/// What the samples are made of.
#[derive(Debug, Clone)]
pub struct Samples {
    /// The language of the interface.
    pub language: Language,
    /// The kind of system.
    pub platform: Platform,
    /// The name of a device.
    pub name: DeviceName,
    /// Texts that were copied.
    pub texts: Vec<String>,
    /// What systems and other programs say about a problem.
    pub reason: String,
}

/// A made-up device.
pub fn device(number: u8) -> DeviceId {
    DeviceId::from_bytes([number; 32])
}

fn text(name: &str, value: &str) -> Fields {
    Fields::from([(name.to_owned(), value.to_owned())])
}

/// The settings page does not depend on who runs the background service, but its first
/// switch does.
const BY_INTERFACE: Seen = Seen {
    installed: Some(false),
    program: None,
    own: true,
};

/// What only happens if the background service is another program than the interface, or if
/// there is a window to close.
const ONLY_COMPUTERS: [&str; 12] = [
    "setup Login",
    "setup login working",
    "setup LoginFailed",
    "setup WrongPlace",
    "service older",
    "service newer",
    "service foreign",
    "checked other copy",
    "old extension",
    "closing",
    "quitting",
    "quitting own",
];

/// The program of this app.
const OWN_PROGRAM: &str = "/opt/rclinc";

/// Another copy of it.
const OTHER_PROGRAM: &str = "/usr/bin/rclinc";

/// See [`BY_INTERFACE`].
fn by_system(program: &str) -> Seen {
    Seen {
        installed: Some(true),
        program: Some(program.to_owned()),
        own: false,
    }
}

/// How the background service of a phone is run: as a part of the app, which the system can
/// neither install nor start at login.
const IN_APP: Seen = BY_INTERFACE;

impl Samples {
    fn is_phone(&self) -> bool {
        self.platform == Platform::Android
    }

    /// How the background service is run if everything is as usual.
    fn usually(&self) -> Seen {
        match self.is_phone() {
            true => IN_APP,
            false => by_system(OWN_PROGRAM),
        }
    }

    /// What the interface knows about the computer.
    pub fn surroundings(&self) -> Surroundings {
        Surroundings {
            platform: self.platform,
            language: self.language,
            computer: self.name.as_str().to_owned(),
            version: "1.2.3".to_owned(),
            program: Some(OWN_PROGRAM.to_owned()),
            lasting: true,
            in_image: false,
            needs_extension: false,
            is_open: true,
            knows_closing: false,
            is_new: false,
            updates: Updates::default(),
        }
    }

    /// How things are for a device with two others, one of them connected.
    pub fn status(&self) -> StatusReport {
        StatusReport {
            id: device(1),
            name: self.name.clone(),
            group: GroupReport::Member,
            clipboard: Some(ClipboardReport {
                backend: "test".to_owned(),
                degraded: None,
            }),
            notifications: Some(NotifyReport::On),
            members: 3,
            online: 1,
            peers: Vec::new(),
            history: self.texts.len(),
            dropped_sensitive: 0,
            dropped_too_large: 0,
            dropped_clock_exhausted: 0,
            unknown_sensitivity: 0,
            ignored: 0,
            direction: Direction::Both,
            pause: None,
            public_blocked: false,
            images: Some(true),
        }
    }

    fn peer(&self, number: u8, online: Option<bool>, path: Option<(bool, &str)>) -> PeerReport {
        PeerReport {
            id: device(number),
            name: self.name.clone(),
            introducer: device(1),
            introducer_revoked: number == 4,
            online,
            path: path.map(|(relayed, remote)| PathReport {
                relayed,
                remote: remote.to_owned(),
                rtt: Duration::from_millis(3),
            }),
            address: None,
            version_gap: None,
            about: None,
            kind: Default::default(),
        }
    }

    /// This device and others that are connected in every possible way.
    pub fn devices(&self) -> Vec<PeerReport> {
        vec![
            self.peer(1, None, None),
            self.peer(2, Some(true), Some((false, "192.168.1.5:7420"))),
            self.peer(3, Some(true), Some((false, "203.0.113.9:7420"))),
            self.peer(4, Some(true), Some((true, "relay.example"))),
            self.peer(5, Some(true), Some((false, "[2001:db8::1]:7420"))),
            self.peer(6, Some(true), None),
            self.peer(7, Some(false), None),
        ]
    }

    /// The same, but some use another version of rclinc.
    pub fn devices_of_other_versions(&self) -> Vec<PeerReport> {
        let gap = |number, gap| PeerReport {
            version_gap: Some(gap),
            ..self.peer(number, Some(false), None)
        };
        vec![
            self.peer(1, None, None),
            gap(2, VersionGap::Newer),
            gap(3, VersionGap::Other),
            PeerReport {
                address: Some(([192, 168, 1, 5], 7420).into()),
                ..gap(4, VersionGap::Other)
            },
        ]
    }

    /// The texts as the background service returns them.
    pub fn copies(&self, show: bool) -> Vec<HistoryReport> {
        let copies = self.texts.iter().enumerate();
        copies
            .map(|(index, text)| HistoryReport {
                ts: LamportTs {
                    counter: 100 - index as u64,
                    device: device(2),
                },
                origin: self.name.as_str().to_owned(),
                length: text.len(),
                hash: ContentHash::of(text).short(),
                text: show.then(|| ClipText::new(text.as_str())),
                image: None,
            })
            .collect()
    }

    /// An image in each state, the first one here.
    pub fn images(&self) -> Vec<HistoryReport> {
        let states = [
            ImageState::Here,
            ImageState::Fetching { percent: 45 },
            ImageState::Available,
            ImageState::Unavailable,
        ];
        let images = states
            .into_iter()
            .zip([5_000, 1_300_000, 16 * 1024 * 1024, 900]);
        let images = images.zip(0_u8..);
        images
            .map(|((state, length), number)| HistoryReport {
                ts: LamportTs {
                    counter: 200 - u64::from(number),
                    device: device(2),
                },
                origin: self.name.as_str().to_owned(),
                length,
                hash: ContentHash::of_bytes(&[number]).short(),
                text: None,
                image: Some(ImageReport {
                    width: 1920,
                    height: 1080 + u32::from(number),
                    state,
                }),
            })
            .collect()
    }

    /// One event of each kind.
    pub fn events(&self) -> Vec<LoggedEvent> {
        let label = |number| DeviceLabel {
            id: device(number),
            name: (number != 9).then(|| self.name.clone()),
        };
        let kinds = [
            EventKind::ThisDeviceJoined,
            EventKind::DeviceJoined {
                device: label(2),
                introducer: label(1),
                introducer_revoked: false,
            },
            EventKind::DeviceJoined {
                device: label(3),
                introducer: label(2),
                introducer_revoked: true,
            },
            EventKind::DeviceRevoked {
                device: label(2),
                issuer: label(1),
            },
            EventKind::StrangerRefused { device: label(9) },
            EventKind::PairingFailed {
                device: label(9),
                wrong_code: true,
            },
            EventKind::PairingFailed {
                device: label(9),
                wrong_code: false,
            },
            EventKind::JoinFailed { device: label(9) },
            EventKind::WrongDevice {
                device: label(2),
                address: ([192, 168, 1, 5], 7420).into(),
            },
            EventKind::OtherVersion {
                device: label(2),
                gap: VersionGap::Other,
                is_repeated: false,
            },
            EventKind::OtherVersion {
                device: label(3),
                gap: VersionGap::Newer,
                is_repeated: true,
            },
            EventKind::Misbehaved { device: label(2) },
            EventKind::ClockExhausted,
            EventKind::ImageTooLarge,
            EventKind::ImageUnavailable,
            EventKind::ThisDeviceRevoked,
        ];
        let ages = [90_000_u64, 7_300, 130, 5].into_iter().cycle();
        let events = kinds.into_iter().zip(ages).zip(0..);
        events
            .map(|((kind, age), number)| LoggedEvent {
                time: NOW.as_secs() - age,
                warning: number % 2 == 0,
                text: self.reason.clone(),
                kind,
                number,
            })
            .collect()
    }

    /// What the background service knows about itself.
    pub fn diagnosis(&self, program: &str) -> Diagnosis {
        Diagnosis {
            version: "1.2.3".to_owned(),
            program: Some(program.to_owned()),
            status: self.status(),
            addresses: Vec::new(),
            mdns: true,
            dns: true,
            dns_reached: Some(true),
            relay: true,
            relays: Vec::new(),
            extension: None,
            counter: 0,
        }
    }

    /// The findings of `rclinc doctor`, one of each kind there is and all as good as `level`.
    pub fn report(&self, level: &str) -> CheckReport {
        let kinds = [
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
            "local_network",
            "discovery",
            "camera",
            "background",
            "asus",
            "notifications",
            "something new",
        ];
        // The rest is about the two programs of a computer.
        let is_there = |kind: &&str| {
            let others: &[&str] = match self.is_phone() {
                true => &["version", "control", "extension", "firewall"],
                false => &[
                    "local_network",
                    "discovery",
                    "camera",
                    "background",
                    "asus",
                    "notifications",
                ],
            };
            !others.contains(kind)
        };
        let checks = kinds.into_iter().filter(is_there).map(|kind| Check {
            check: kind.to_owned(),
            level: level.to_owned(),
            text: self.reason.clone(),
            advice: Some(self.reason.clone()),
        });
        CheckReport {
            checks: checks.collect(),
            redacted: format!("first line\n{}", self.reason),
        }
    }

    /// Without any connection yet.
    pub fn start(&self) -> Model {
        Model::start(self.surroundings(), Ok(Settings::default())).0
    }

    /// Connected and with everything asked for.
    pub fn connected(&self, status: StatusReport, seen: Seen) -> Model {
        let mut model = self.start();
        model.handle(Input::Connected { events: 100, seen }, NOW);
        for response in [
            Response::Status(Box::new(status)),
            Response::Peers(self.devices()),
            Response::History(self.copies(true)),
            Response::Events(self.events()),
        ] {
            model.handle(Input::Answered(Purpose::Refresh, Ok(response)), NOW);
        }
        let diagnosis = Response::Diagnosis(Box::new(self.diagnosis(OWN_PROGRAM)));
        model.handle(Input::Answered(Purpose::Program, Ok(diagnosis)), NOW);
        model
    }

    fn new_device(&self) -> Model {
        let status = StatusReport {
            group: GroupReport::None,
            members: 0,
            online: 0,
            ..self.status()
        };
        self.connected(status, BY_INTERFACE)
    }

    fn after(mut model: Model, inputs: impl IntoIterator<Item = Input>) -> Model {
        for input in inputs {
            model.handle(input, NOW);
        }
        model
    }

    fn acting(model: Model, actions: impl IntoIterator<Item = Action>) -> Model {
        let act = |action| Input::Act(action, Fields::new());
        Self::after(model, actions.into_iter().map(act))
    }

    fn with(&self, change: impl FnOnce(&mut StatusReport)) -> Model {
        let mut status = self.status();
        change(&mut status);
        self.connected(status, self.usually())
    }

    fn setups(&self, all: &mut Vec<(String, Model)>) {
        let new = self.new_device();
        for step in [
            Step::Welcome,
            Step::Name,
            Step::Kind,
            Step::Join,
            Step::Login,
            Step::Done,
        ] {
            let model = Self::acting(new.clone(), [Action::Setup(step)]);
            all.push((format!("setup {step:?}"), model));
        }
        let bad_name = Input::Act(Action::TakeName, text("name", " "));
        let named = Self::acting(new.clone(), [Action::Setup(Step::Name)]);
        all.push(("setup bad name".into(), Self::after(named, [bad_name])));
        let founding = Self::acting(new.clone(), [Action::Setup(Step::Kind), Action::Found]);
        all.push(("setup founding".into(), founding));

        let join = [Action::Setup(Step::Join), Action::OtherNetwork(true)];
        let other = Self::acting(new.clone(), join.clone());
        all.push(("setup other network".into(), other.clone()));
        for (name, code, id) in [("code", "12345", ""), ("id", "123456", "abc")] {
            let mut fields = text("code", code);
            fields.extend(text("id", id));
            let model = Self::after(other.clone(), [Input::Act(Action::Join, fields)]);
            all.push((format!("setup bad {name}"), model));
        }
        let here = Self::acting(new, [Action::Setup(Step::Join)]);
        let sent = Input::Act(Action::Join, text("code", "123456"));
        let joining = Self::after(here, [sent]);
        all.push(("setup joining".into(), joining.clone()));
        for problem in [
            JoinProblem::NobodyFound,
            JoinProblem::NobodyReachable,
            JoinProblem::NobodyOpen,
            JoinProblem::NoDiscovery,
            JoinProblem::Unreachable,
            JoinProblem::WrongDevice,
            JoinProblem::NotOpen,
            JoinProblem::WrongCode,
            JoinProblem::Interrupted,
            JoinProblem::Refused,
            JoinProblem::NotPossible,
        ] {
            let failed = Input::Answered(Purpose::Join, Err(self.reason.clone()));
            let why = Response::JoinProblem(Some(problem));
            let why = Input::Answered(Purpose::JoinProblem, Ok(why));
            let model = Self::after(joining.clone(), [failed, why]);
            all.push((format!("setup failed {problem:?}"), model));
        }
        let login = Self::acting(self.new_device(), [Action::Setup(Step::Login)]);
        let working = Self::acting(login, [Action::TakeLogin]);
        all.push(("setup login working".into(), working.clone()));
        for trouble in [Trouble::LoginFailed, Trouble::WrongPlace] {
            let failure = Failure {
                trouble,
                details: self.reason.clone(),
            };
            let model = Self::after(working.clone(), [Input::LoginChanged(Err(failure))]);
            all.push((format!("setup {trouble:?}"), model));
        }
    }

    fn adding(&self, all: &mut Vec<(String, Model)>) {
        let model = Self::acting(self.with(|_| {}), [Action::Add]);
        all.push(("adding working".into(), model.clone()));
        let refused = Input::Answered(Purpose::Code, Err(self.reason.clone()));
        let refused = Self::after(model.clone(), [refused]);
        all.push(("adding refused".into(), refused));
        // Never fails, because it is less than a million.
        let Ok(code) = PairingCode::try_from(12_345) else {
            return;
        };
        let code = Input::Answered(Purpose::Code, Ok(Response::PairingCode(code)));
        let offered = Self::after(model, [code]);
        all.push(("adding code".into(), offered.clone()));
        let addresses = Response::Addresses {
            device: device(1),
            addresses: vec![SocketAddr::from(([192, 0, 2, 7], 7420))],
        };
        let addresses = Input::Answered(Purpose::Addresses, Ok(addresses));
        let offered = Self::after(offered, [addresses]);
        all.push(("adding scan".into(), offered.clone()));
        for (name, outcome) in [
            (
                "done",
                PairingReport::Paired {
                    device: device(2),
                    name: self.name.clone(),
                },
            ),
            ("failed", PairingReport::Failed(self.reason.clone())),
            ("expired", PairingReport::Expired),
        ] {
            let state = Response::Pairing(outcome);
            let state = Input::Answered(Purpose::CodeState, Ok(state));
            let model = Self::after(offered.clone(), [state]);
            all.push((format!("adding {name}"), model));
        }
    }

    fn states(&self, all: &mut Vec<(String, Model)>) {
        all.push(("starting".into(), self.start()));
        let loss = |loss| Input::NoConnection(loss, self.usually());
        for (name, input) in [
            ("older", loss(Loss::Older)),
            ("newer", loss(Loss::Newer)),
            (
                "not started",
                Input::Started(Err(Failure {
                    trouble: Trouble::ServiceFailed,
                    details: self.reason.clone(),
                })),
            ),
        ] {
            let model = Self::after(self.start(), [input]);
            all.push((format!("service {name}"), model));
        }
        let lost = Self::after(self.with(|_| {}), [loss(Loss::NotRunning)]);
        all.push(("service lost".into(), lost.clone()));
        let mut stopped = lost;
        stopped.handle(loss(Loss::NotRunning), NOW + Duration::from_secs(60));
        all.push(("service stopped".into(), stopped));
        let mistake = Model::start(self.surroundings(), Err(self.reason.clone())).0;
        all.push(("settings unreadable".into(), mistake));

        let minutes = |minutes: u64| Some(crate::model::milliseconds(NOW) + minutes * 60_000);
        let pause = |until| move |status: &mut StatusReport| status.pause = Some(Pause { until });
        for (name, model) in [
            ("one online", self.with(|_| {})),
            ("two online", self.with(|status| status.online = 2)),
            ("nobody online", self.with(|status| status.online = 0)),
            (
                "alone",
                self.with(|status| (status.members, status.online) = (1, 0)),
            ),
            (
                "joining",
                self.with(|status| status.group = GroupReport::Joining(device(2))),
            ),
            (
                "removed",
                self.with(|status| status.group = GroupReport::Revoked),
            ),
            (
                "exhausted",
                self.with(|status| status.dropped_clock_exhausted = 1),
            ),
            ("paused", self.with(pause(None))),
            ("paused a minute", self.with(pause(minutes(1)))),
            ("paused 12 minutes", self.with(pause(minutes(12)))),
            ("paused 90 minutes", self.with(pause(minutes(90)))),
            (
                "only sends",
                self.with(|status| status.direction = Direction::SendOnly),
            ),
            (
                "only receives",
                self.with(|status| status.direction = Direction::ReceiveOnly),
            ),
            (
                "clipboard",
                self.with(|status| {
                    let degraded = Some(self.reason.clone());
                    let backend = "test".to_owned();
                    status.clipboard = Some(ClipboardReport { backend, degraded });
                }),
            ),
            (
                "one not shared",
                self.with(|status| status.dropped_sensitive = 1),
            ),
            (
                "several not shared",
                self.with(|status| status.dropped_too_large = 4),
            ),
        ] {
            all.push((name.to_owned(), model));
        }
    }

    fn tabs(&self, all: &mut Vec<(String, Model)>) {
        let model = self.with(|_| {});
        let empty = Input::Answered(Purpose::Refresh, Ok(Response::History(Vec::new())));
        all.push(("nothing copied".into(), Self::after(model.clone(), [empty])));
        let copied = Response::Copied {
            length: 1,
            hash: "00".to_owned(),
        };
        let copied = Input::Answered(Purpose::Copy, Ok(copied));
        all.push(("copied".into(), Self::after(model.clone(), [copied])));
        let gone = Input::Answered(Purpose::Copy, Err(self.reason.clone()));
        all.push(("copy gone".into(), Self::after(model.clone(), [gone])));
        let search = Input::Act(Action::Search, text("search", "\u{1f50d} nothing"));
        all.push(("nothing found".into(), Self::after(model.clone(), [search])));
        all.push(("hidden".into(), self.hidden()));
        self.with_images(&model, all);
        if !self.is_phone() {
            self.with_extension(all);
        } else {
            self.with_phone(all);
        }

        for tab in [Tab::Devices, Tab::Check, Tab::Settings] {
            let model = Self::acting(model.clone(), [Action::Go(tab)]);
            all.push((format!("{tab:?}"), model));
        }
        let clearing = Self::acting(model.clone(), [Action::AskClear]);
        all.push(("clearing".into(), clearing.clone()));
        let working = Self::acting(clearing, [Action::Clear]);
        all.push(("clearing working".into(), working.clone()));
        let done = [
            Input::Answered(Purpose::Clear, Ok(Response::Done)),
            Input::Answered(Purpose::Refresh, Ok(Response::History(Vec::new()))),
        ];
        all.push(("cleared".into(), Self::after(working.clone(), done)));
        let refused = Input::Answered(Purpose::Clear, Err(self.reason.clone()));
        all.push(("not cleared".into(), Self::after(working, [refused])));

        let removing = Self::acting(model.clone(), [Action::AskRemove(device(2))]);
        all.push(("removing".into(), removing.clone()));
        let working = Self::acting(removing, [Action::Remove(device(2))]);
        all.push(("removing working".into(), working.clone()));
        let purpose = Purpose::Remove(device(2));
        let done = Input::Answered(purpose.clone(), Ok(Response::Done));
        all.push((
            "removed device".into(),
            Self::after(working.clone(), [done]),
        ));
        let refused = Input::Answered(purpose, Err(self.reason.clone()));
        all.push(("not removed".into(), Self::after(working, [refused])));

        let checking = Self::acting(model.clone(), [Action::Check]);
        all.push(("checking".into(), checking.clone()));
        for level in ["ok", "warn", "fail"] {
            let checked = Input::Checked(Ok(self.report(level)));
            let model = Self::after(checking.clone(), [checked]);
            all.push((format!("checked {level}"), model));
        }
        for (name, dns, dns_reached) in [("off", false, None), ("not known", true, None)] {
            let diagnosis = Diagnosis {
                dns,
                dns_reached,
                ..self.diagnosis(OWN_PROGRAM)
            };
            let diagnosis = Response::Diagnosis(Box::new(diagnosis));
            let inputs = [
                Input::Answered(Purpose::Program, Ok(diagnosis)),
                Input::Checked(Ok(self.report("ok"))),
            ];
            let model = Self::after(checking.clone(), inputs);
            all.push((format!("lookup {name}"), model));
        }
        if !self.is_phone() {
            self.other_copies(all);
        }

        let devices = Response::Peers(self.devices_of_other_versions());
        let versions = Input::Answered(Purpose::Refresh, Ok(devices));
        let versions = Self::after(model.clone(), [versions]);
        let devices = Self::acting(versions.clone(), [Action::Go(Tab::Devices)]);
        all.push(("devices of other versions".into(), devices));
        let failed = Input::NoBrowser(self.reason.clone());
        let failed = Self::after(versions.clone(), [failed]);
        all.push(("no browser".into(), failed));
        let mut report = self.report("fail");
        report.checks.retain(|check| check.check == "members");
        let checked = Self::acting(versions, [Action::Check]);
        let checked = Self::after(checked, [Input::Checked(Ok(report))]);
        all.push(("checked other versions".into(), checked));

        let other = Response::Diagnosis(Box::new(self.diagnosis(OTHER_PROGRAM)));
        let other = Input::Answered(Purpose::Program, Ok(other));
        let one = CheckReport {
            checks: self.report("warn").checks.into_iter().take(1).collect(),
            ..self.report("ok")
        };
        let other = Self::after(checking.clone(), [other, Input::Checked(Ok(one))]);
        all.push(("checked other copy".into(), other.clone()));
        let failed = Input::Checked(Err(self.reason.clone()));
        all.push(("check failed".into(), Self::after(checking, [failed])));
        self.moving(all);
        let quiet = Input::Answered(Purpose::Refresh, Ok(Response::Events(Vec::new())));
        let quiet = Self::after(model.clone(), [quiet]);
        let quiet = Self::acting(quiet, [Action::Go(Tab::Check)]);
        all.push(("no events".into(), quiet));

        let settings = Self::acting(model.clone(), [Action::Go(Tab::Settings)]);
        let change = crate::Change::Notify(false);
        let failed = Input::Saved(change, Err(self.reason.clone()));
        let failed = Self::after(settings.clone(), [failed]);
        all.push(("settings not saved".into(), failed));
        let foreign = self.connected(self.status(), Seen::default());
        let saved = Input::Saved(change, Ok(Settings::default()));
        let foreign = Self::after(foreign, [saved]);
        all.push(("service foreign".into(), foreign));
        self.updates(&settings, all);
        let asked = Self::acting(settings, [Action::AskStartOver]);
        all.push(("starting over".into(), asked.clone()));
        let working = Self::acting(asked, [Action::StartOver]);
        all.push(("starting over working".into(), working.clone()));
        let failed = Input::StartedOver(Err(self.reason.clone()));
        all.push(("not started over".into(), Self::after(working, [failed])));
        let closing = Self::after(model.clone(), [Input::Closed]);
        all.push(("closing".into(), closing));
        all.push(("quitting".into(), Self::acting(model, [Action::AskQuit])));
        let own = self.connected(self.status(), BY_INTERFACE);
        all.push(("quitting own".into(), Self::acting(own, [Action::AskQuit])));
    }

    /// Everything about images.
    fn with_images(&self, model: &Model, all: &mut Vec<(String, Model)>) {
        let history = |copies| Input::Answered(Purpose::Refresh, Ok(Response::History(copies)));
        let images = self.images();
        let hash = images[0].hash.clone();
        let picture = Response::Thumbnail(Some(Thumbnail(picture())));
        let picture = Input::Answered(Purpose::Thumbnail(hash.clone()), Ok(picture));
        let mut copies = images.clone();
        copies.extend(self.copies(true));
        let shown = Self::after(model.clone(), [history(copies), picture.clone()]);
        all.push(("images".into(), shown.clone()));

        let hidden = Self::after(self.hidden(), [history(images.clone())]);
        all.push(("images hidden".into(), hidden.clone()));
        let revealed = Self::acting(hidden, [Action::Reveal(hash)]);
        let revealed = Self::after(revealed, [picture]);
        all.push(("images revealed".into(), revealed));

        let there = &images[2];
        let coming = Response::Fetching {
            length: there.length,
            hash: there.hash.clone(),
        };
        let coming = Input::Answered(Purpose::Copy, Ok(coming));
        let coming = Self::after(shown.clone(), [coming]);
        all.push(("image coming".into(), coming.clone()));
        let failed = Self::after(coming, [history(images)]);
        all.push(("image gone".into(), failed));

        let mut devices = self.devices();
        let about = |protocol, images| AboutReport {
            protocol,
            version: (protocol > 1).then(|| "0.2.0".to_owned()),
            images,
        };
        let abouts = [about(1, false), about(2, false), about(2, true)];
        for (device, about) in devices.iter_mut().skip(1).zip(abouts) {
            device.about = Some(about);
        }
        devices[2].kind = DeviceKind::Phone;
        devices[3].kind = DeviceKind::Tablet;
        let devices = Input::Answered(Purpose::Refresh, Ok(Response::Peers(devices)));
        let devices = Self::after(model.clone(), [devices]);
        let devices = Self::acting(devices, [Action::Go(Tab::Devices)]);
        all.push(("devices with and without images".into(), devices));

        let old = self.with(|status| {
            status.clipboard = Some(ClipboardReport {
                backend: "gnome".to_owned(),
                degraded: Some(self.reason.clone()),
            });
        });
        let diagnosis = Diagnosis {
            extension: Some(ExtensionReport::Older),
            ..self.diagnosis(OWN_PROGRAM)
        };
        let diagnosis = Response::Diagnosis(Box::new(diagnosis));
        let diagnosis = Input::Answered(Purpose::Program, Ok(diagnosis));
        all.push(("old extension".into(), Self::after(old, [diagnosis])));
    }

    /// Everything that can be wrong with the extension for GNOME.
    pub fn extensions(&self) -> Vec<(&'static str, Extension)> {
        let path = |place: &str| format!("{place}/gnome-shell/extensions/rclinc@localhost");
        let home = || path("/home/someone/.local/share");
        let system = || path("/usr/share");
        let covered = |obstacle| Extension::Covered {
            path: home(),
            obstacle,
        };
        let off = |all| Extension::Off {
            path: system(),
            all,
        };
        vec![
            ("login", Extension::NeedsLogin { path: system() }),
            ("covered", covered(None)),
            ("kept", covered(Some(self.reason.clone()))),
            ("off", off(false)),
            ("all off", off(true)),
            ("missing", Extension::Missing { old: None }),
            ("outdated", Extension::Missing { old: Some(home()) }),
            (
                "failing",
                Extension::Fails {
                    path: system(),
                    reason: self.reason.clone(),
                },
            ),
        ]
    }

    /// On GNOME with Wayland, where the clipboard does not work as it should.
    pub fn on_gnome(&self, extension: Extension) -> Model {
        let mut model = self.with(|status| {
            status.clipboard = Some(ClipboardReport {
                backend: "gnome".to_owned(),
                degraded: Some(self.reason.clone()),
            });
        });
        model.around.needs_extension = true;
        model.around.platform = Platform::Linux;
        Self::after(model, [Input::Extension(Some(extension))])
    }

    /// Everything about the extension for GNOME.
    /// What only a phone can need from its user.
    fn with_phone(&self, all: &mut Vec<(String, Model)>) {
        let lost = Failure {
            trouble: Trouble::KeyLost,
            details: self.reason.clone(),
        };
        let lost = [
            Input::NoConnection(Loss::NotRunning, IN_APP),
            Input::Started(Err(lost)),
        ];
        all.push(("key lost".into(), Self::after(self.start(), lost)));
        let join = Self::acting(self.new_device(), [Action::Setup(Step::Join)]);
        let moving = Self::acting(self.with(|_| {}), [Action::AskMove]);
        // Never fails, because it is less than a million.
        let code = PairingCode::try_from(12_345).ok();
        let other = code.map(|code| Invitation::new(device(2), code, &[]).to_string());
        for (name, page) in [("setup", &join), ("moving", &moving)] {
            let scanned = Input::Scanned(other.clone().unwrap_or_default());
            let model = Self::after(page.clone(), [scanned]);
            all.push((format!("{name}, scanned"), model));
        }
        let own = code_of(&moving);
        for (name, text) in [
            ("foreign", self.reason.clone()),
            ("newer", "RCLINC 2 something".to_owned()),
            ("damaged", "RCLINC 1 something".to_owned()),
            ("own", own),
        ] {
            let model = Self::after(moving.clone(), [Input::Scanned(text)]);
            all.push((format!("moving, scanned {name}"), model));
        }
        let broken = Self::after(join.clone(), [Input::NotScanned(self.reason.clone())]);
        all.push(("setup, no camera".into(), broken));
        for grant in [Grant::Open, Grant::Refused] {
            let model = Self::acting(join.clone(), [Action::Scan]);
            let model = Self::after(model, [allowing(Permit::Camera, grant)]);
            all.push((format!("setup, camera {grant:?}"), model));
        }
        for grant in [Grant::Given, Grant::Open, Grant::Refused] {
            let phone = allowing(Permit::LocalNetwork, grant);
            let join = Self::acting(self.new_device(), [Action::Setup(Step::Join)]);
            let join = Self::after(join, [phone.clone()]);
            all.push((format!("setup Join, local network {grant:?}"), join));
            let moving = Self::acting(self.with(|_| {}), [Action::AskMove]);
            let moving = Self::after(moving, [phone.clone()]);
            all.push((format!("moving, local network {grant:?}"), moving));
            let level = match grant {
                Grant::Given => "ok",
                _ => "warn",
            };
            let report = Input::Checked(Ok(self.report(level)));
            let checked = Self::acting(self.with(|_| {}), [Action::Check]);
            let checked = Self::after(checked, [phone, report]);
            all.push((format!("checked, local network {grant:?}"), checked));
            let keeps = Settings {
                keep_connected: true,
                ..Settings::default()
            };
            let keeps = Input::Saved(crate::Change::KeepConnected(true), Ok(keeps));
            let notices = allowing(Permit::Notifications, grant);
            let settings = Self::acting(self.with(|_| {}), [Action::Go(Tab::Settings)]);
            let settings = Self::after(settings, [keeps, notices]);
            all.push((format!("staying connected, notices {grant:?}"), settings));
        }
        for clip in [Clip::Sendable, Clip::Image, Clip::Private, Clip::Other] {
            let phone = Phone {
                clip: Some(clip),
                ..Phone::default()
            };
            let model = Self::after(self.with(|_| {}), [Input::Phone(phone)]);
            all.push((format!("clipboard {clip:?}"), model));
        }
        for outcome in [
            Outcome::Sent(1),
            Outcome::Sent(2),
            Outcome::Waiting,
            Outcome::Private,
            Outcome::Empty,
            Outcome::TooLarge,
            Outcome::ImageTooLarge,
            Outcome::ImagesOff,
            Outcome::Canceled,
            Outcome::Other,
            Outcome::Paused,
            Outcome::ReceiveOnly,
            Outcome::Failed(self.reason.clone()),
        ] {
            let name = format!("sending {outcome:?}");
            let sent = Self::after(self.with(|_| {}), [Input::Sent(outcome)]);
            all.push((name, sent));
        }
        let early = Self::after(self.new_device(), [Input::Sent(Outcome::NotSetUp)]);
        all.push(("sending before the setup".into(), early));
    }

    fn with_extension(&self, all: &mut Vec<(String, Model)>) {
        let failed = |trouble| {
            Err(Failure {
                trouble,
                details: self.reason.clone(),
            })
        };
        for (name, extension) in self.extensions() {
            let model = self.on_gnome(extension.clone());
            all.push((format!("extension {name}"), model.clone()));
            let checked = Self::acting(model, [Action::Check]);
            let report = Input::Checked(Ok(self.report("warn")));
            let checked = Self::after(checked, [report]);
            all.push((format!("checked extension {name}"), checked));
            let mut new = self.new_device();
            new.around.needs_extension = true;
            let new = Self::after(new, [Input::Extension(Some(extension))]);
            let new = Self::acting(new, [Action::PlanLogin(false), Action::TakeLogin]);
            all.push((format!("setup extension {name}"), new));
        }
        let works = self.on_gnome(Extension::Works);
        let works = Self::acting(works, [Action::Check]);
        let works = Self::after(works, [Input::Checked(Ok(self.report("warn")))]);
        all.push(("extension unnoticed".into(), works));

        let find = |wanted| {
            let mut cases = self.extensions().into_iter();
            let found = cases.find(|(name, _)| *name == wanted);
            self.on_gnome(found.map_or(Extension::Works, |(_, extension)| extension))
        };
        let removing = Self::acting(find("covered"), [Action::AskRemoveExtension]);
        all.push(("removing extension".into(), removing.clone()));
        let working = Self::acting(removing, [Action::RemoveExtension]);
        all.push(("removing extension working".into(), working.clone()));
        let refused = Input::ExtensionRemoved(failed(Trouble::ExtensionNotRemoved));
        let refused = Self::after(working.clone(), [refused]);
        all.push(("extension not removed".into(), refused));
        let login = self.extensions().into_iter().map(|(_, it)| it).next();
        let done = [Input::Extension(login), Input::ExtensionRemoved(Ok(()))];
        all.push(("extension removed".into(), Self::after(working, done)));

        let allowing = Self::acting(find("all off"), [Action::EnableExtension]);
        all.push(("allowing extensions".into(), allowing));
        let working = Self::acting(find("off"), [Action::EnableExtension]);
        let refused = Input::ExtensionEnabled(failed(Trouble::ExtensionNotTurnedOn));
        let refused = Self::after(working.clone(), [refused]);
        all.push(("extension not turned on".into(), refused));
        let done = [
            Input::Extension(Some(Extension::Works)),
            Input::ExtensionEnabled(Ok(())),
        ];
        all.push(("extension turned on".into(), Self::after(working, done)));

        let leaving = Self::acting(find("login"), [Action::AskLogOut]);
        all.push(("logging out".into(), leaving.clone()));
        let working = Self::acting(leaving, [Action::LogOut]);
        let refused = Input::LogoutAsked(failed(Trouble::LogoutFailed));
        all.push(("logout failed".into(), Self::after(working, [refused])));
    }

    /// Everything about new versions of rclinc.
    fn updates(&self, settings: &Model, all: &mut Vec<(String, Model)>) {
        let looking = Self::acting(settings.clone(), [Action::CheckUpdate]);
        all.push(("looking for an update".into(), looking.clone()));
        let answer = |number: &str| Input::Newest(Ok(number.parse().ok()));
        for (name, number) in [("newest version", "1.2.3"), ("newer version", "1.2.4")] {
            let known = Self::after(looking.clone(), [answer(number)]);
            all.push((format!("settings with the {name}"), known.clone()));
            let recent = Self::acting(known, [Action::Go(Tab::Recent)]);
            all.push((format!("recent with the {name}"), recent.clone()));
            let skipped = Self::acting(recent, [Action::SkipUpdate]);
            all.push((format!("recent without the {name}"), skipped));
        }
        for reason in [
            NoAnswer::Offline,
            NoAnswer::TooSlow,
            NoAnswer::TooMany,
            NoAnswer::NoRelease,
            NoAnswer::Strange,
        ] {
            let failed = Self::after(looking.clone(), [Input::Newest(Err(reason))]);
            all.push((format!("update {reason:?}"), failed.clone()));
            if reason == NoAnswer::Offline {
                let again = Self::acting(failed, [Action::CheckUpdate]);
                all.push(("looking again too soon".into(), again));
            }
        }
        let local = Settings {
            local_only: true,
            ..Settings::default()
        };
        let local = Input::Saved(crate::Change::LocalOnly(true), Ok(local));
        let status = Response::Status(Box::new(self.status()));
        let back = [
            local,
            Input::Connected {
                events: 100,
                seen: self.usually(),
            },
            Input::Answered(Purpose::Refresh, Ok(status)),
        ];
        let local = Self::after(settings.clone(), back);
        all.push(("settings for the local network".into(), local));
    }

    /// Connecting a computer that is set up already to other devices.
    fn moving(&self, all: &mut Vec<(String, Model)>) {
        let asked = Self::acting(self.with(|_| {}), [Action::AskMove]);
        all.push(("moving".into(), asked.clone()));
        let mut alone = self.with(|status| (status.members, status.online) = (1, 0));
        let only = self.devices().into_iter().take(1).collect();
        let only = Input::Answered(Purpose::Refresh, Ok(Response::Peers(only)));
        alone = Self::after(alone, [only]);
        let alone = Self::acting(alone, [Action::AskMove]);
        all.push(("moving alone".into(), alone));
        let removed = self.with(|status| status.group = GroupReport::Revoked);
        let devices = Self::acting(removed.clone(), [Action::Go(Tab::Devices)]);
        all.push(("devices after removal".into(), devices));
        let removed = Self::acting(removed, [Action::AskMove]);
        all.push(("moving after removal".into(), removed));

        let other = Self::acting(asked.clone(), [Action::OtherNetwork(true)]);
        all.push(("moving other network".into(), other.clone()));
        for (name, code, id) in [("code", "12345", ""), ("id", "123456", "abc")] {
            let mut fields = text("code", code);
            fields.extend(text("id", id));
            let model = Self::after(other.clone(), [Input::Act(Action::Move, fields)]);
            all.push((format!("moving bad {name}"), model));
        }
        let sent = Input::Act(Action::Move, text("code", "123456"));
        let leaving = Self::after(asked, [sent]);
        all.push(("moving leaving".into(), leaving.clone()));
        let failed = Input::StartedOver(Err(self.reason.clone()));
        let failed = Self::after(leaving.clone(), [failed]);
        all.push(("moving not started over".into(), failed));

        let status = |group| {
            let status = StatusReport {
                group,
                members: 0,
                online: 0,
                ..self.status()
            };
            Input::Answered(Purpose::Refresh, Ok(Response::Status(Box::new(status))))
        };
        let seen = self.usually();
        let started = [
            Input::StartedOver(Ok(())),
            Input::Connected { events: 0, seen },
            status(GroupReport::None),
        ];
        let joining = Self::after(leaving, started);
        all.push(("moving joining".into(), joining.clone()));
        for problem in [
            JoinProblem::NobodyFound,
            JoinProblem::NobodyReachable,
            JoinProblem::NobodyOpen,
            JoinProblem::NoDiscovery,
            JoinProblem::WrongDevice,
            JoinProblem::WrongCode,
            JoinProblem::Interrupted,
            JoinProblem::Refused,
            JoinProblem::NotPossible,
        ] {
            let failed = Input::Answered(Purpose::Join, Err(self.reason.clone()));
            let why = Response::JoinProblem(Some(problem));
            let why = Input::Answered(Purpose::JoinProblem, Ok(why));
            let model = Self::after(joining.clone(), [failed, why]);
            all.push((format!("moving failed {problem:?}"), model));
        }
        let paired = Input::Answered(Purpose::Join, Ok(Response::Paired(device(2))));
        let paired = Self::after(joining, [paired]);
        let member = StatusReport {
            members: 7,
            ..self.status()
        };
        let member = Response::Status(Box::new(member));
        let arrived = [
            Input::Answered(Purpose::Refresh, Ok(member)),
            Input::Answered(Purpose::Refresh, Ok(Response::Peers(self.devices()))),
        ];
        let arrived = Self::after(paired.clone(), arrived);
        all.push(("moved".into(), arrived));
        let mut waiting = Self::after(paired, [status(GroupReport::Joining(device(2)))]);
        waiting.handle(Input::Tick, NOW + Duration::from_secs(60));
        all.push(("moved, but the other is off".into(), waiting));
    }

    /// With another copy of rclinc on the computer, or an old one.
    fn other_copies(&self, all: &mut Vec<(String, Model)>) {
        let from_image = Surroundings {
            lasting: false,
            in_image: true,
            ..self.surroundings()
        };
        let from_image = Model::start(from_image, Ok(Settings::default())).0;
        all.push(("welcome from an image".into(), {
            let new = Surroundings {
                is_new: true,
                in_image: true,
                ..self.surroundings()
            };
            Model::start(new, Ok(Settings::default())).0
        }));
        let status = Response::Status(Box::new(self.status()));
        let connected = [
            Input::Connected {
                events: 100,
                seen: Seen::default(),
            },
            Input::Answered(Purpose::Refresh, Ok(status)),
        ];
        let connected = Self::after(from_image.clone(), connected);
        all.push(("recent from an image".into(), connected));
        let older = |seen| Input::NoConnection(Loss::Older, seen);
        let other = by_system(OTHER_PROGRAM);
        let copy = Self::after(self.start(), [older(other.clone())]);
        all.push(("service older copy".into(), copy.clone()));
        let place = Self::after(from_image.clone(), [older(other.clone())]);
        all.push(("service older place".into(), place));
        let manual = Self::after(self.start(), [older(Seen::default())]);
        all.push(("service older manual".into(), manual));
        let failure = |trouble| Failure {
            trouble,
            details: self.reason.clone(),
        };
        let missing = [
            Input::NoConnection(Loss::NotRunning, other.clone()),
            Input::Started(Err(failure(Trouble::ServiceFailed))),
        ];
        all.push(("copy missing".into(), Self::after(self.start(), missing)));

        let replacing = Self::acting(copy, [Action::AskReplace]);
        all.push(("replacing".into(), replacing.clone()));
        let working = Self::acting(replacing, [Action::Replace]);
        all.push(("replacing working".into(), working.clone()));
        let done = Self::after(working.clone(), [Input::Replaced(Ok(()))]);
        all.push(("replaced".into(), done));
        let failed = Input::Replaced(Err(failure(Trouble::ReplaceFailed)));
        all.push(("not replaced".into(), Self::after(working, [failed])));

        // The control channel is the same, but not the rest.
        let version = CheckReport {
            checks: self.report("warn").checks.into_iter().take(1).collect(),
            ..self.report("ok")
        };
        for (name, model, seen) in [
            ("own copy", self.start(), by_system(OWN_PROGRAM)),
            ("another copy", self.start(), other.clone()),
            ("another copy, from an image", from_image, other),
            ("a copy started by hand", self.start(), Seen::default()),
        ] {
            let status = Response::Status(Box::new(self.status()));
            let diagnosis = self.diagnosis(seen.program.as_deref().unwrap_or(OTHER_PROGRAM));
            let inputs = [
                Input::Connected { events: 0, seen },
                Input::Answered(Purpose::Refresh, Ok(status)),
                Input::Answered(
                    Purpose::Program,
                    Ok(Response::Diagnosis(Box::new(diagnosis))),
                ),
            ];
            let model = Self::after(model, inputs);
            let settings = Self::acting(model.clone(), [Action::Go(Tab::Settings)]);
            all.push((format!("settings with {name}"), settings));
            let checking = Self::acting(model, [Action::Check]);
            let checked = Self::after(checking, [Input::Checked(Ok(version.clone()))]);
            all.push((format!("version of {name}"), checked));
        }
    }

    /// With texts that are only shown on request.
    pub fn hidden(&self) -> Model {
        let settings = Settings {
            hide_previews: true,
            ..Settings::default()
        };
        let saved = Input::Saved(crate::Change::HidePreviews(true), Ok(settings));
        let copies = Response::History(self.copies(false));
        let copies = Input::Answered(Purpose::Refresh, Ok(copies));
        Self::after(self.with(|_| {}), [saved, copies])
    }

    /// Every page in every state that there is on this kind of system, with a name that says
    /// which one it is.
    pub fn all(&self) -> Vec<(String, Model)> {
        let mut all = Vec::new();
        self.states(&mut all);
        self.setups(&mut all);
        self.adding(&mut all);
        self.tabs(&mut all);
        if self.is_phone() {
            all.retain(|(name, _)| !ONLY_COMPUTERS.contains(&name.as_str()));
        }
        all
    }
}

/// The user has answered one question of the system.
fn allowing(permit: Permit, grant: Grant) -> Input {
    Input::Phone(Phone {
        permits: [(permit, grant)].into(),
        ..Phone::default()
    })
}

/// A QR code of the device itself.
fn code_of(model: &Model) -> String {
    let status = model.status.as_ref();
    let code = PairingCode::try_from(0).ok();
    let own = status.zip(code);
    own.map(|(status, code)| Invitation::new(status.id, code, &[]).to_string())
        .unwrap_or_default()
}
