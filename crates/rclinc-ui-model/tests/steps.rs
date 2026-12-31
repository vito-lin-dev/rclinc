//! What follows from what the user does and what the background service says.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_client::{
    DeviceLabel, EventKind, GroupReport, HistoryReport, ImageState, JoinProblem, LoggedEvent,
    PairingReport, Request, Response, StatusReport, Thumbnail, Topic,
};
use rclinc_core::{
    Command, DeviceName, Direction, PairingCode, Pause, PeerAddr, Selection, VersionGap,
};
use rclinc_ui_model::{
    Action, Block, Change, Effect, Failure, Fields, Input, Language, Loss, Model, Owner, Page,
    Platform, Purpose, Seen, Settings, Step, Surroundings, Tab, Text, Trouble, Updates,
    samples::{self, NOW, Samples, device},
};
use rclinc_update::{Problem as NoAnswer, Version};

const OWN: Seen = Seen {
    installed: Some(false),
    program: None,
    own: true,
};

/// The program of this app starts at login.
fn service() -> Seen {
    Seen {
        installed: Some(true),
        program: samples().surroundings().program,
        own: false,
    }
}

/// Another copy does.
fn other_copy() -> Seen {
    Seen {
        program: Some("/usr/local/bin/rclinc".to_owned()),
        ..service()
    }
}

fn samples() -> Samples {
    Samples {
        language: Language::English,
        platform: Platform::Linux,
        name: DeviceName::new("laptop").unwrap(),
        texts: vec!["first".to_owned(), "second".to_owned()],
        reason: "no".to_owned(),
    }
}

/// The model with a clock.
struct App {
    model: Model,
    now: Duration,
}

impl App {
    fn new(model: Model) -> Self {
        Self { model, now: NOW }
    }

    /// Set up already, with two other devices.
    fn running(seen: Seen) -> Self {
        let samples = samples();
        Self::new(samples.connected(samples.status(), seen))
    }

    /// Before the first setup, run by the interface.
    fn fresh() -> Self {
        let samples = samples();
        let status = StatusReport {
            group: GroupReport::None,
            ..samples.status()
        };
        Self::new(samples.connected(status, OWN))
    }

    fn handle(&mut self, input: Input) -> Vec<Effect> {
        self.model.handle(input, self.now)
    }

    fn act(&mut self, action: Action) -> Vec<Effect> {
        self.handle(Input::Act(action, Fields::new()))
    }

    fn typing(&mut self, action: Action, fields: &[(&str, &str)]) -> Vec<Effect> {
        let fields = fields.iter();
        let fields = fields.map(|(id, text)| ((*id).to_owned(), (*text).to_owned()));
        self.handle(Input::Act(action, fields.collect()))
    }

    fn answer(&mut self, purpose: Purpose, response: Response) -> Vec<Effect> {
        self.handle(Input::Answered(purpose, Ok(response)))
    }

    fn refuse(&mut self, purpose: Purpose) -> Vec<Effect> {
        self.handle(Input::Answered(purpose, Err("because".to_owned())))
    }

    fn lose(&mut self, loss: Loss, seen: Seen) -> Vec<Effect> {
        self.handle(Input::NoConnection(loss, seen))
    }

    fn page(&self) -> &Page {
        self.model.page()
    }

    /// The problems on the page.
    fn troubles(&self) -> Vec<Trouble> {
        let view = self.model.view(self.now);
        let known = |sentences: [&str; 3]| {
            let mut all = Trouble::ALL.iter().copied();
            all.find(|trouble| Language::English.trouble(*trouble) == sentences)
        };
        let blocks = view.blocks.iter();
        blocks
            .filter_map(|block| match block {
                Block::Problem { what, why, fix, .. } => {
                    known([what.as_str(), why.as_str(), fix.as_str()])
                }
                _ => None,
            })
            .collect()
    }

    fn says(&self, text: Text) -> bool {
        let page = serde_json::to_string(&self.model.view(self.now)).unwrap();
        let text = serde_json::to_string(Language::English.text(text)).unwrap();
        page.contains(text.trim_matches('"'))
    }
}

fn command(purpose: Purpose, command: Command) -> Vec<Effect> {
    vec![Effect::Ask(purpose, Request::Command(command))]
}

fn code(text: &str) -> PairingCode {
    text.parse().unwrap()
}

fn event(number: u64, kind: EventKind) -> LoggedEvent {
    LoggedEvent {
        time: NOW.as_secs(),
        warning: false,
        text: String::new(),
        kind,
        number,
    }
}

fn joined(number: u64) -> LoggedEvent {
    let label = |number| DeviceLabel {
        id: device(number),
        name: Some(DeviceName::new("phone").unwrap()),
    };
    event(
        number,
        EventKind::DeviceJoined {
            device: label(2),
            introducer: label(1),
            introducer_revoked: false,
        },
    )
}

// ---- first setup

/// The system may ask something as soon as the background service starts.
#[test]
fn nothing_starts_before_the_first_page_has_been_read() {
    let samples = samples();
    let around = Surroundings {
        is_new: true,
        ..samples.surroundings()
    };
    let (model, effects) = Model::start(around, Ok(Settings::default()));
    let mut app = App::new(model);
    assert_eq!(effects, [Effect::Connect { later: false }]);
    let nobody = Seen::default();
    let later = [Effect::Connect { later: true }];
    for _ in 0..3 {
        assert_eq!(app.lose(Loss::NotRunning, nobody.clone()), later);
        app.now += Duration::from_secs(60);
    }
    assert_eq!(*app.page(), Page::Setup(Step::Welcome));
    assert!(app.says(Text::QuestionsLinux));
    let mut quitting = App::new(app.model.clone());
    assert_eq!(quitting.act(Action::AskQuit), [Effect::Quit]);

    let now = [Effect::Connect { later: false }];
    assert_eq!(app.act(Action::Setup(Step::Name)), now);
    let start = [Effect::Start(Owner::Interface)];
    assert_eq!(app.lose(Loss::NotRunning, nobody.clone()), start);
    // Nobody can go further than this before it runs.
    app.typing(Action::TakeName, &[("name", "laptop")]);
    assert!(app.says(Text::StateStarting) && !app.says(Text::KindFirst));
    app.handle(Input::Connected {
        events: 0,
        seen: OWN,
    });
    assert!(app.says(Text::KindFirst));
    assert_eq!(app.act(Action::AskQuit), [Effect::ShowWindow]);
}

/// Somebody else may have started it, for example in a terminal.
#[test]
fn a_service_that_runs_already_is_used_on_a_new_computer_too() {
    let samples = samples();
    let around = Surroundings {
        is_new: true,
        ..samples.surroundings()
    };
    let (model, _) = Model::start(around, Ok(Settings::default()));
    let mut app = App::new(model);
    app.handle(Input::Connected {
        events: 0,
        seen: service(),
    });
    app.answer(
        Purpose::Refresh,
        Response::Status(Box::new(samples.status())),
    );
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

#[test]
fn the_first_device_gets_a_group_and_a_code() {
    let mut app = App::fresh();
    assert_eq!(*app.page(), Page::Setup(Step::Welcome));
    app.act(Action::Setup(Step::Name));
    assert!(
        serde_json::to_string(&app.model.view(NOW))
            .unwrap()
            .contains("laptop")
    );
    app.typing(Action::TakeName, &[("name", "  My Mac ")]);
    assert_eq!(*app.page(), Page::Setup(Step::Kind));

    let name = Some(DeviceName::new("My Mac").unwrap());
    let expected = command(Purpose::Found, Command::Init { name });
    assert_eq!(app.act(Action::Found), expected);
    // The news may come before the answer.
    let status = Response::Status(Box::new(samples().status()));
    app.answer(Purpose::Refresh, status);
    assert_eq!(*app.page(), Page::Setup(Step::Kind));

    let effects = app.answer(Purpose::Found, Response::Done);
    assert_eq!(effects, [Effect::Ask(Purpose::Code, Request::PairStart)]);
    assert_eq!(*app.page(), Page::Adding);
    app.answer(Purpose::Code, Response::PairingCode(code("012345")));
    assert!(app.says(Text::AddHow));
    assert!(
        serde_json::to_string(&app.model.view(NOW))
            .unwrap()
            .contains("012 345")
    );

    let paired = PairingReport::Paired {
        device: device(2),
        name: DeviceName::new("phone").unwrap(),
    };
    let effects = app.handle(Input::Changed(Topic::Pairing));
    assert_eq!(
        effects,
        [Effect::Ask(Purpose::CodeState, Request::PairStatus)]
    );
    app.answer(Purpose::CodeState, Response::Pairing(paired));
    assert!(app.says(Text::AddAnother));
    assert_eq!(app.act(Action::EndAdding), []);
    assert_eq!(*app.page(), Page::Setup(Step::Login));

    assert_eq!(app.act(Action::TakeLogin), [Effect::SetLogin(true)]);
    let effects = app.handle(Input::LoginChanged(Ok(())));
    assert_eq!(effects, [Effect::Connect { later: false }]);
    assert_eq!(*app.page(), Page::Setup(Step::Done));
    app.act(Action::Finish);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

#[test]
fn a_device_can_be_added_later_and_the_code_becomes_void() {
    let mut app = App::fresh();
    app.act(Action::Setup(Step::Kind));
    app.act(Action::Found);
    app.answer(Purpose::Found, Response::Done);
    app.answer(Purpose::Code, Response::PairingCode(code("012345")));
    let effects = app.act(Action::EndAdding);
    assert_eq!(effects, [Effect::Ask(Purpose::EndCode, Request::PairStop)]);
    assert_eq!(*app.page(), Page::Setup(Step::Login));
    // Without starting at login.
    app.act(Action::PlanLogin(false));
    assert_eq!(app.act(Action::TakeLogin), []);
    assert_eq!(*app.page(), Page::Setup(Step::Done));
}

#[test]
fn every_step_leads_back() {
    let mut app = App::fresh();
    for (step, before) in [
        (Step::Name, Step::Welcome),
        (Step::Kind, Step::Name),
        (Step::Join, Step::Kind),
    ] {
        app.act(Action::Setup(step));
        let view = app.model.view(NOW);
        let has_back = view.blocks.iter().any(|block| match block {
            Block::Buttons { buttons } => {
                let mut buttons = buttons.iter();
                buttons.any(|button| button.action == Action::Setup(before))
            }
            _ => false,
        });
        assert!(has_back, "{step:?}");
        app.act(Action::Setup(before));
        assert_eq!(*app.page(), Page::Setup(before));
    }
    // What was typed is still there afterwards.
    app.typing(Action::Setup(Step::Welcome), &[("name", "typed")]);
    app.act(Action::Setup(Step::Name));
    let view = serde_json::to_string(&app.model.view(NOW)).unwrap();
    assert!(view.contains("\"typed\""));
}

#[test]
fn impossible_names_are_refused() {
    let long = "x".repeat(200);
    for name in ["", "   ", long.as_str(), "a\u{7}b"] {
        let mut app = App::fresh();
        app.act(Action::Setup(Step::Name));
        assert_eq!(app.typing(Action::TakeName, &[("name", name)]), []);
        assert_eq!(*app.page(), Page::Setup(Step::Name));
        assert_eq!(app.troubles(), [Trouble::NameInvalid]);
        app.typing(Action::TakeName, &[("name", "fine")]);
        assert_eq!(*app.page(), Page::Setup(Step::Kind));
        assert_eq!(app.troubles(), []);
    }
}

#[test]
fn a_computer_without_a_usable_name_can_still_be_set_up() {
    let around = Surroundings {
        computer: String::new(),
        ..samples().surroundings()
    };
    let (mut model, _) = Model::start(around, Ok(Settings::default()));
    let act = |action| Input::Act(action, Fields::new());
    assert_eq!(model.handle(act(Action::Found), NOW), []);
    assert_eq!(*model.page(), Page::Setup(Step::Name));
}

fn join_request(peer: Option<PeerAddr>) -> Vec<Effect> {
    let name = Some(DeviceName::new("laptop").unwrap());
    let code = code("012345");
    let request = Request::PairJoin { code, peer, name };
    vec![Effect::Ask(Purpose::Join, request)]
}

#[test]
fn a_code_leads_to_the_other_devices() {
    for typed in ["012345", " 012 345 ", "012-345", "０１２３４５"] {
        let mut app = App::fresh();
        app.act(Action::Setup(Step::Join));
        assert_eq!(
            app.typing(Action::Join, &[("code", typed)]),
            join_request(None)
        );
        assert!(app.says(Text::JoinRunning));
        // The news may come before the answer.
        let joining = StatusReport {
            group: GroupReport::Joining(device(2)),
            ..samples().status()
        };
        app.answer(Purpose::Refresh, Response::Status(Box::new(joining)));
        assert_eq!(*app.page(), Page::Setup(Step::Join));
        app.answer(Purpose::Join, Response::Paired(device(2)));
        assert_eq!(*app.page(), Page::Setup(Step::Login));
    }
}

#[test]
fn a_wrong_format_is_noticed_before_anything_is_sent() {
    for typed in ["", "12345", "1234567", "12a456"] {
        let mut app = App::fresh();
        app.act(Action::Setup(Step::Join));
        assert_eq!(app.typing(Action::Join, &[("code", typed)]), []);
        assert_eq!(app.troubles(), [Trouble::CodeInvalid]);
    }
}

#[test]
fn a_device_in_another_network_is_named_by_its_id() {
    let mut app = App::fresh();
    app.act(Action::Setup(Step::Join));
    app.act(Action::OtherNetwork(true));
    for wrong in ["", "abc", "zz"] {
        let fields = [("code", "012345"), ("id", wrong)];
        assert_eq!(app.typing(Action::Join, &fields), []);
        assert_eq!(app.troubles(), [Trouble::IdInvalid]);
    }
    let id = device(2);
    let fields = [("code", "012345"), ("id", &*format!(" {id}\n"))];
    let effects = app.typing(Action::Join, &fields);
    assert_eq!(effects, join_request(Some(id.into())));
}

#[test]
fn each_way_joining_can_fail_has_its_own_way_out() {
    use JoinProblem::*;
    let again = Action::JoinAgain;
    let other_code = Action::Setup(Step::Join);
    for (problem, trouble, way_out) in [
        (
            NobodyFound,
            Trouble::NobodyFound,
            Action::OtherNetwork(true),
        ),
        (NobodyReachable, Trouble::NobodyReachable, again.clone()),
        (NobodyOpen, Trouble::NobodyOpen, other_code.clone()),
        (NotOpen, Trouble::NobodyOpen, other_code.clone()),
        (NoDiscovery, Trouble::SearchOff, Action::OtherNetwork(true)),
        (Unreachable, Trouble::Unreachable, again.clone()),
        (WrongDevice, Trouble::WrongDevice, again.clone()),
        (WrongCode, Trouble::WrongCode, other_code.clone()),
        (Interrupted, Trouble::Interrupted, other_code),
        (Refused, Trouble::Refused, Action::AskStartOver),
        (NotPossible, Trouble::JoinImpossible, again),
    ] {
        let mut app = App::fresh();
        app.act(Action::Setup(Step::Join));
        app.typing(Action::Join, &[("code", "012345")]);
        let effects = app.refuse(Purpose::Join);
        let question = Effect::Ask(Purpose::JoinProblem, Request::JoinProblem);
        assert_eq!(effects, [question]);
        app.answer(Purpose::JoinProblem, Response::JoinProblem(Some(problem)));
        assert_eq!(app.troubles(), [trouble]);
        assert_eq!(*app.page(), Page::Setup(Step::Join));
        let view = app.model.view(NOW);
        let offers = view.blocks.iter().any(|block| match block {
            Block::Problem { buttons, .. } => buttons.iter().any(|button| button.action == way_out),
            _ => false,
        });
        assert!(offers, "{problem:?}");
        let effects = app.act(way_out.clone());
        assert_eq!(app.troubles(), []);
        match way_out {
            Action::JoinAgain => assert_eq!(effects, join_request(None)),
            Action::OtherNetwork(_) => assert!(app.says(Text::JoinOtherHow)),
            Action::AskStartOver => {
                assert_eq!(*app.page(), Page::StartingOver);
                app.act(Action::Dismiss);
                assert_eq!(*app.page(), Page::Setup(Step::Join));
            }
            _ => assert!(app.says(Text::CodeLabel)),
        }
    }
}

#[test]
fn whoever_runs_the_service_decides_when_it_starts() {
    for (seen, expected) in [
        (OWN, Page::Setup(Step::Login)),
        (service(), Page::Setup(Step::Done)),
        // Started in a terminal.
        (Seen::default(), Page::Setup(Step::Done)),
    ] {
        let samples = samples();
        let status = StatusReport {
            group: GroupReport::None,
            ..samples.status()
        };
        let mut app = App::new(samples.connected(status, seen));
        app.act(Action::Setup(Step::Join));
        app.typing(Action::Join, &[("code", "012345")]);
        app.answer(Purpose::Join, Response::Paired(device(2)));
        assert_eq!(*app.page(), expected);
    }
}

#[test]
fn a_device_set_up_elsewhere_ends_the_setup() {
    let mut app = App::fresh();
    let status = Response::Status(Box::new(samples().status()));
    app.answer(Purpose::Refresh, status);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

#[test]
fn nothing_starts_at_login_from_a_place_that_vanishes() {
    let around = Surroundings {
        lasting: false,
        ..samples().surroundings()
    };
    let (model, _) = Model::start(around, Ok(Settings::default()));
    let mut app = App::new(model);
    app.act(Action::Setup(Step::Login));
    // Off from the beginning.
    assert_eq!(app.act(Action::TakeLogin), []);
    assert_eq!(*app.page(), Page::Setup(Step::Done));
    assert_eq!(app.act(Action::SetLogin(true)), []);
    assert_eq!(app.troubles(), [Trouble::WrongPlace]);
}

// ---- the background service

#[test]
fn a_service_that_is_not_running_is_started() {
    for (seen, owner) in [
        (service(), Owner::System),
        (Seen { own: false, ..OWN }, Owner::Interface),
        (Seen::default(), Owner::Interface),
    ] {
        let mut app = App::new(samples().start());
        let effects = app.lose(Loss::NotRunning, seen.clone());
        assert_eq!(effects, [Effect::Start(owner)]);
        let effects = app.handle(Input::Started(Ok(())));
        assert_eq!(effects, [Effect::Connect { later: false }]);
        // It needs a moment.
        let effects = app.lose(Loss::NotRunning, seen.clone());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        assert_eq!(app.troubles(), []);
        app.now += Duration::from_secs(30);
        let effects = app.lose(Loss::NotRunning, seen.clone());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        assert_eq!(app.troubles(), [Trouble::ServiceFailed]);
        app.act(Action::StartService);
        assert_eq!(
            app.lose(Loss::NotRunning, seen.clone()),
            [Effect::Start(owner)]
        );
    }
}

#[test]
fn whoever_could_not_start_it_says_why() {
    let mut app = App::new(samples().start());
    app.lose(Loss::NotRunning, service());
    let failure = Failure {
        trouble: Trouble::ServiceFailed,
        details: "the reason".to_owned(),
    };
    let effects = app.handle(Input::Started(Err(failure)));
    assert_eq!(effects, [Effect::Connect { later: true }]);
    app.now += Duration::from_secs(30);
    app.lose(Loss::NotRunning, service());
    let view = serde_json::to_string(&app.model.view(app.now)).unwrap();
    assert!(view.contains("the reason"));
}

#[test]
fn a_lost_connection_comes_back_by_itself() {
    let mut app = App::running(service());
    for _ in 0..5 {
        let effects = app.lose(Loss::NotRunning, service());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        assert!(app.says(Text::StateReconnecting));
        app.now += Duration::from_secs(1);
    }
    let seen = service();
    let effects = app.handle(Input::Connected { events: 0, seen });
    assert!(effects.contains(&Effect::Ask(Purpose::Refresh, Request::Status)));
    assert!(app.says(Text::StateOne));

    app.lose(Loss::NotRunning, service());
    app.now += Duration::from_secs(30);
    let effects = app.lose(Loss::NotRunning, service());
    assert_eq!(effects, [Effect::Connect { later: true }]);
    assert_eq!(app.troubles(), [Trouble::ServiceStopped]);
}

#[test]
fn the_wrong_version_is_named() {
    for (loss, trouble) in [
        (Loss::Older, Trouble::ServiceOlder),
        (Loss::Newer, Trouble::ServiceNewer),
    ] {
        let mut app = App::new(samples().start());
        let effects = app.lose(loss, service());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        assert_eq!(app.troubles(), [trouble]);
    }
    // What the system runs can be started again after an update.
    let mut app = App::new(samples().start());
    app.lose(Loss::Older, service());
    let effects = app.act(Action::RestartService);
    assert_eq!(effects, [Effect::Restart(Owner::System)]);
}

/// Restarting only helps if it is this app that starts at login.
#[test]
fn the_advice_for_an_old_version_depends_on_where_it_comes_from() {
    let unreadable = Seen {
        program: None,
        ..service()
    };
    let nothing = Seen {
        installed: Some(false),
        ..Seen::default()
    };
    for (seen, lasting, trouble) in [
        (service(), true, Trouble::ServiceOlder),
        (service(), false, Trouble::ServiceOlder),
        (OWN, true, Trouble::ServiceOlder),
        (other_copy(), true, Trouble::ServiceOlderCopy),
        (other_copy(), false, Trouble::ServiceOlderPlace),
        // This app would have written settings that it can read.
        (unreadable, true, Trouble::ServiceOlderCopy),
        (nothing, true, Trouble::ServiceOlderManual),
        (Seen::default(), true, Trouble::ServiceOlderManual),
    ] {
        let around = Surroundings {
            lasting,
            ..samples().surroundings()
        };
        let mut app = App::new(Model::start(around, Ok(Settings::default())).0);
        let effects = app.lose(Loss::Older, seen.clone());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        assert_eq!(app.troubles(), [trouble], "{seen:?}");
    }
}

#[test]
fn another_copy_is_only_replaced_after_a_second_yes() {
    let mut app = App::new(samples().start());
    app.lose(Loss::Older, other_copy());
    assert_eq!(app.act(Action::Replace), []);
    app.act(Action::AskReplace);
    assert!(app.says(Text::ReplaceKeeps) && app.says(Text::ReplaceOther));
    // It goes on trying to connect meanwhile.
    app.lose(Loss::Older, other_copy());
    assert_eq!(*app.page(), Page::Replacing);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));

    app.act(Action::AskReplace);
    assert_eq!(app.act(Action::Replace), [Effect::Replace]);
    assert!(app.says(Text::Working) && !app.says(Text::Cancel));
    // The old one ends, and nobody starts another one in between.
    for _ in 0..3 {
        let effects = app.lose(Loss::NotRunning, other_copy());
        assert_eq!(effects, [Effect::Connect { later: true }]);
        app.now += Duration::from_secs(1);
    }
    let effects = app.handle(Input::Replaced(Ok(())));
    assert_eq!(effects, [Effect::Connect { later: false }]);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
    assert_eq!(app.troubles(), []);
    assert!(app.says(Text::ReplaceDone));
    app.handle(Input::Connected {
        events: 0,
        seen: service(),
    });
    // There is nothing left to replace.
    assert_eq!(app.act(Action::AskReplace), []);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

#[test]
fn a_copy_that_could_not_be_replaced_can_be_tried_again() {
    let mut app = App::new(samples().start());
    app.lose(Loss::Older, other_copy());
    app.act(Action::AskReplace);
    app.act(Action::Replace);
    let failure = Failure {
        trouble: Trouble::ReplaceFailed,
        details: "the reason".to_owned(),
    };
    app.handle(Input::Replaced(Err(failure)));
    assert_eq!(*app.page(), Page::Replacing);
    assert_eq!(app.troubles(), [Trouble::ReplaceFailed]);
    let view = serde_json::to_string(&app.model.view(app.now)).unwrap();
    assert!(view.contains("the reason"));
    assert_eq!(app.act(Action::Replace), [Effect::Replace]);
}

#[test]
fn nothing_is_replaced_from_a_place_that_vanishes() {
    let around = Surroundings {
        lasting: false,
        ..samples().surroundings()
    };
    let mut app = App::new(Model::start(around, Ok(Settings::default())).0);
    app.lose(Loss::NotRunning, other_copy());
    assert_eq!(app.act(Action::AskReplace), []);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
    assert_eq!(app.troubles(), [Trouble::WrongPlace]);
    assert_eq!(app.act(Action::Replace), []);
}

// ---- the same as on the command line

#[test]
fn buttons_send_what_the_command_line_sends() {
    let mut app = App::running(service());
    let now = u64::try_from(NOW.as_millis()).unwrap();
    // `rclinc pause` and `rclinc pause 5m`
    let pause = |until| command(Purpose::Pause, Command::Pause(Pause { until }));
    assert_eq!(app.act(Action::Pause(None)), pause(None));
    let effects = app.act(Action::Pause(Some(5)));
    assert_eq!(effects, pause(Some(now + 300_000)));
    // `rclinc resume`
    let resume = command(Purpose::Pause, Command::Resume);
    assert_eq!(app.act(Action::Resume), resume);
    // `rclinc copy <hash>`
    let hash = samples().copies(true)[1].hash.clone();
    let selection = Selection::Hash(hash.parse().unwrap());
    let effects = app.act(Action::Copy(hash));
    assert_eq!(effects, command(Purpose::Copy, Command::Copy(selection)));
    app.answer(Purpose::Copy, Response::Done);
    assert!(app.says(Text::EntryCopied));
    app.now += Duration::from_secs(10);
    assert!(!app.says(Text::EntryCopied));
    // `rclinc history --show`
    let show = Effect::Ask(Purpose::Refresh, Request::History { show: true });
    assert!(app.handle(Input::Changed(Topic::History)).contains(&show));
}

#[test]
fn a_device_is_only_removed_after_a_second_yes() {
    let mut app = App::running(service());
    let id = device(2);
    assert_eq!(app.act(Action::Remove(id)), []);
    app.act(Action::AskRemove(device(3)));
    assert_eq!(app.act(Action::Remove(id)), []);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    assert_eq!(app.act(Action::Remove(device(3))), []);

    // `rclinc revoke <id>`
    app.act(Action::AskRemove(id));
    let revoke = Command::Revoke {
        device: id,
        cascade: false,
    };
    let effects = app.act(Action::Remove(id));
    assert_eq!(effects, command(Purpose::Remove(id), revoke));
    app.answer(Purpose::Remove(id), Response::Done);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
}

#[test]
fn recent_copies_are_only_cleared_after_a_second_yes() {
    let mut app = App::running(service());
    assert_eq!(app.act(Action::Clear), []);
    assert_eq!(app.act(Action::AskClear), []);
    assert_eq!(*app.page(), Page::Clearing);
    assert_eq!(app.act(Action::Dismiss), []);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
    assert_eq!(app.act(Action::Clear), []);

    // `rclinc clear`
    app.act(Action::AskClear);
    let effects = app.act(Action::Clear);
    assert_eq!(effects, command(Purpose::Clear, Command::ClearHistory));
    app.answer(Purpose::Clear, Response::Done);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
    assert!(app.says(Text::ClearDone));
    app.answer(Purpose::Refresh, Response::History(Vec::new()));
    // Now there is nothing left to clear.
    assert!(!app.says(Text::ClearAll));
    assert_eq!(app.act(Action::AskClear), []);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

#[test]
fn a_failure_to_clear_keeps_the_question() {
    let mut app = App::running(service());
    app.act(Action::AskClear);
    app.act(Action::Clear);
    app.handle(Input::Answered(Purpose::Clear, Err("no".to_owned())));
    assert_eq!(*app.page(), Page::Clearing);
    assert_eq!(app.troubles(), [Trouble::RequestFailed]);
}

// ---- settings

#[test]
fn settings_are_saved_and_used() {
    let mut app = App::running(service());
    for (action, change, restarts) in [
        (Action::SetLanguage(None), Change::Language(None), false),
        (Action::SetHide(false), Change::HidePreviews(false), false),
        (Action::SetNotify(false), Change::Notify(false), true),
        (
            Action::SetDirection(Direction::SendOnly),
            Change::Direction(Direction::SendOnly),
            true,
        ),
        (Action::SetLocalOnly(true), Change::LocalOnly(true), true),
    ] {
        assert_eq!(app.act(action), [Effect::Save(change)]);
        let seen = service();
        app.handle(Input::Connected { events: 0, seen });
        let effects = app.handle(Input::Saved(change, Ok(Settings::default())));
        let restart = Effect::Restart(Owner::System);
        assert_eq!(effects.contains(&restart), restarts, "{change:?}");
    }
    let settings = Settings {
        language: Some(Language::Chinese),
        ..Settings::default()
    };
    let change = Change::Language(settings.language);
    app.handle(Input::Saved(change, Ok(settings)));
    assert_eq!(app.model.view(NOW).language, "zh-Hant");
}

/// The background service may have read the settings before the second change.
#[test]
fn a_setting_changed_during_a_restart_takes_effect_as_well() {
    let mut app = App::running(service());
    let saved = |change| Input::Saved(change, Ok(Settings::default()));
    let restart = Effect::Restart(Owner::System);
    let first = app.handle(saved(Change::Direction(Direction::SendOnly)));
    assert!(first.contains(&restart));
    assert_eq!(app.handle(saved(Change::LocalOnly(true))), []);
    let connected = Input::Connected {
        events: 0,
        seen: service(),
    };
    assert!(app.handle(connected.clone()).contains(&restart));
    assert!(!app.handle(connected).contains(&restart));
}

/// The others have removed it already.
#[test]
fn starting_over_after_a_removal_leaves_nothing_to_remove() {
    let samples = samples();
    let old = "(0101010101)";
    for (group, expected) in [(GroupReport::Member, true), (GroupReport::Revoked, false)] {
        let status = StatusReport {
            group,
            ..samples.status()
        };
        let mut app = App::new(samples.connected(status, service()));
        app.act(Action::AskStartOver);
        assert_eq!(*app.page(), Page::StartingOver);
        let page = serde_json::to_string(&app.model.view(NOW)).unwrap();
        assert_eq!(page.contains(old), expected, "{group:?} {page}");
    }
}

/// Not every desktop shows the icon, so everything in its menu is also in the window.
#[test]
fn the_window_can_do_what_the_menu_can() {
    let mut app = App::running(service());
    let mut window = String::new();
    for tab in [Tab::Recent, Tab::Devices, Tab::Check, Tab::Settings] {
        app.act(Action::Go(tab));
        window += &format!("{:?}", app.model.view(NOW));
    }
    let items = app.model.tray(NOW).items;
    for action in items.into_iter().filter_map(|item| item.action) {
        let is_there = window.contains(&format!("action: {action:?},"));
        assert!(is_there || action == Action::Open, "{action:?}");
    }
}

#[test]
fn hiding_copies_forgets_them_at_once() {
    let mut app = App::running(service());
    let settings = Settings {
        hide_previews: true,
        ..Settings::default()
    };
    let effects = app.handle(Input::Saved(Change::HidePreviews(true), Ok(settings)));
    let ask = Effect::Ask(Purpose::Refresh, Request::History { show: false });
    assert_eq!(effects, [ask]);
    assert!(!format!("{:?}", app.model.view(NOW)).contains("first"));
    // An answer to an earlier request comes too late.
    let late = Response::History(samples().copies(true));
    app.answer(Purpose::Refresh, late);
    assert!(!format!("{:?}", app.model.view(NOW)).contains("first"));
}

#[test]
fn a_service_of_somebody_else_is_not_restarted_or_replaced() {
    let mut app = App::running(Seen::default());
    let change = Change::LocalOnly(true);
    let effects = app.handle(Input::Saved(change, Ok(Settings::default())));
    assert_eq!(effects, []);
    assert_eq!(app.troubles(), [Trouble::ServiceForeign]);
    assert_eq!(app.act(Action::SetLogin(true)), []);
    assert_eq!(app.troubles(), [Trouble::ServiceForeign]);
}

#[test]
fn starting_over_needs_a_second_yes_and_leads_to_the_setup() {
    let mut app = App::running(service());
    assert_eq!(app.act(Action::StartOver), []);
    app.act(Action::Go(Tab::Settings));
    app.act(Action::AskStartOver);
    assert!(app.says(Text::StartOverFinal));
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::Tab(Tab::Settings));
    app.act(Action::AskStartOver);
    assert_eq!(app.act(Action::StartOver), [Effect::StartOver]);
    app.handle(Input::StartedOver(Ok(())));
    app.handle(Input::Connected {
        events: 0,
        seen: service(),
    });
    let status = StatusReport {
        group: GroupReport::None,
        ..samples().status()
    };
    app.answer(Purpose::Refresh, Response::Status(Box::new(status)));
    assert_eq!(*app.page(), Page::Setup(Step::Welcome));
}

// ---- connecting a computer that is set up already to other devices

/// How things are for a device in this relation to a group.
fn status(group: GroupReport) -> Response {
    Response::Status(Box::new(StatusReport {
        group,
        ..samples().status()
    }))
}

/// On the page that explains it, with a name that is not that of the computer.
fn about_to_move() -> App {
    let mut app = App::running(service());
    let named = StatusReport {
        name: DeviceName::new("own name").unwrap(),
        ..samples().status()
    };
    app.answer(Purpose::Refresh, Response::Status(Box::new(named)));
    app.act(Action::Go(Tab::Devices));
    assert_eq!(app.act(Action::AskMove), []);
    assert_eq!(*app.page(), Page::Moving);
    app
}

fn move_request(peer: Option<PeerAddr>) -> Effect {
    let name = Some(DeviceName::new("own name").unwrap());
    let code = code("012345");
    Effect::Ask(Purpose::Join, Request::PairJoin { code, peer, name })
}

/// Has left the others, and enters the code with a new identity.
fn moving(peer: Option<PeerAddr>) -> App {
    let mut app = about_to_move();
    let id = peer.map(|peer| peer.device.to_string()).unwrap_or_default();
    app.act(Action::OtherNetwork(peer.is_some()));
    let fields = [("code", "012345"), ("id", &*id)];
    assert_eq!(app.typing(Action::Move, &fields), [Effect::StartOver]);
    app.handle(Input::StartedOver(Ok(())));
    let effects = app.handle(connected());
    assert_eq!(effects.last(), Some(&move_request(peer)));
    app.answer(Purpose::Refresh, status(GroupReport::None));
    app
}

fn connected() -> Input {
    Input::Connected {
        events: 0,
        seen: service(),
    }
}

/// The background service could not join. Returns what the interface does next.
fn fail_to_join(app: &mut App, problem: JoinProblem) -> Vec<Effect> {
    let effects = app.refuse(Purpose::Join);
    let question = Effect::Ask(Purpose::JoinProblem, Request::JoinProblem);
    assert_eq!(effects, [question]);
    app.answer(Purpose::JoinProblem, Response::JoinProblem(Some(problem)))
}

#[test]
fn a_computer_moves_to_other_devices_in_one_go() {
    let mut app = about_to_move();
    assert!(app.says(Text::MoveWhat));
    let effects = app.typing(Action::Move, &[("code", " 012 345 ")]);
    assert_eq!(effects, [Effect::StartOver]);
    // Something is going on all the time, and nothing leads to the first setup.
    let on_the_way = |app: &App, text| {
        assert_eq!(*app.page(), Page::Moving);
        assert!(app.says(text) && app.troubles().is_empty());
    };
    on_the_way(&app, Text::MoveRunning);
    app.lose(Loss::NotRunning, service());
    on_the_way(&app, Text::MoveRunning);
    // The new one may answer before the command that starts it has ended.
    let effects = app.handle(connected());
    assert!(!effects.contains(&move_request(None)));
    app.answer(Purpose::Refresh, status(GroupReport::None));
    on_the_way(&app, Text::MoveRunning);

    let effects = app.handle(Input::StartedOver(Ok(())));
    assert_eq!(effects, [Effect::Connect { later: false }]);
    app.lose(Loss::NotRunning, service());
    on_the_way(&app, Text::MoveRunning);
    let effects = app.handle(connected());
    assert_eq!(effects.last(), Some(&move_request(None)));
    app.answer(Purpose::Refresh, status(GroupReport::None));
    on_the_way(&app, Text::JoinRunning);
    // Connecting once more does not enter the code once more.
    assert!(!app.handle(connected()).contains(&move_request(None)));

    app.answer(Purpose::Join, Response::Paired(device(2)));
    app.answer(Purpose::Refresh, status(GroupReport::None));
    on_the_way(&app, Text::JoinRunning);
    app.answer(Purpose::Refresh, status(GroupReport::Joining(device(2))));
    on_the_way(&app, Text::JoinRunning);
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    assert!(app.says(Text::MoveDone));
}

#[test]
fn the_news_of_having_moved_may_come_before_the_answer() {
    let mut app = moving(None);
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(*app.page(), Page::Moving);
    app.answer(Purpose::Join, Response::Paired(device(2)));
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    assert!(app.says(Text::MoveDone));
}

#[test]
fn nothing_has_changed_after_a_move_was_cancelled() {
    let mut app = about_to_move();
    app.typing(Action::Move, &[("code", "1")]);
    assert_eq!(app.act(Action::Dismiss), []);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    // The confirmation of a page that is not there any more does nothing.
    assert_eq!(app.typing(Action::Move, &[("code", "012345")]), []);
    assert_eq!(app.act(Action::JoinAgain), []);
}

#[test]
fn a_move_with_a_wrong_format_changes_nothing() {
    for (typed, id, trouble) in [
        ("", "", Trouble::CodeInvalid),
        ("12a456", "", Trouble::CodeInvalid),
        ("012345", "abc", Trouble::IdInvalid),
    ] {
        let mut app = about_to_move();
        app.act(Action::OtherNetwork(true));
        let fields = [("code", typed), ("id", id)];
        assert_eq!(app.typing(Action::Move, &fields), []);
        assert_eq!(app.troubles(), [trouble]);
        assert!(app.says(Text::MoveConfirm) && !app.says(Text::MoveLeft));
        // The button of the message only removes that.
        assert_eq!(app.act(Action::AskMove), []);
        assert_eq!((app.troubles(), app.page()), (vec![], &Page::Moving));
        let id = device(2);
        let fields = [("code", "012345"), ("id", &*id.to_string())];
        assert_eq!(app.typing(Action::Move, &fields), [Effect::StartOver]);
    }
}

/// Return in a field sends this. It is not the confirmation.
#[test]
fn only_the_button_leaves_the_devices() {
    let mut app = about_to_move();
    let view = serde_json::to_value(app.model.view(NOW)).unwrap();
    let fields = view["blocks"].as_array().unwrap().iter();
    let fields: Vec<_> = fields.filter(|block| block["kind"] == "field").collect();
    assert_eq!(fields.len(), 1);
    assert!(fields[0]["submit"].is_null());
    app.lose(Loss::NotRunning, service());
    assert_eq!(app.typing(Action::Move, &[("code", "012345")]), []);
}

#[test]
fn a_computer_that_could_not_leave_does_not_join() {
    let mut app = about_to_move();
    app.typing(Action::Move, &[("code", "012345")]);
    let effects = app.handle(Input::StartedOver(Err("no".to_owned())));
    assert_eq!(effects, [Effect::Connect { later: false }]);
    assert_eq!(app.troubles(), [Trouble::StartOverFailed]);
    assert!(!app.says(Text::MoveLeft));
    assert!(!app.handle(connected()).contains(&move_request(None)));
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(app.troubles(), [Trouble::StartOverFailed]);
    // Trying again does both.
    assert_eq!(app.act(Action::JoinAgain), [Effect::StartOver]);
    app.handle(Input::StartedOver(Ok(())));
    let effects = app.handle(connected());
    assert_eq!(effects.last(), Some(&move_request(None)));
}

/// Deleting the key and starting the service again are two steps.
#[test]
fn a_computer_that_has_left_in_spite_of_an_error_says_so() {
    let mut app = about_to_move();
    app.typing(Action::Move, &[("code", "012345")]);
    app.handle(Input::StartedOver(Err("no".to_owned())));
    app.handle(connected());
    app.answer(Purpose::Refresh, status(GroupReport::None));
    assert_eq!(*app.page(), Page::Moving);
    assert!(app.says(Text::MoveLeft));
    assert_eq!(app.act(Action::JoinAgain), [move_request(None)]);
}

#[test]
fn after_leaving_each_failure_has_a_way_out_and_the_name_stays() {
    use JoinProblem::*;
    let again = Action::JoinAgain;
    for (problem, trouble, way_out) in [
        (
            NobodyFound,
            Trouble::NobodyFound,
            Action::OtherNetwork(true),
        ),
        (NobodyReachable, Trouble::NobodyReachable, again.clone()),
        (NobodyOpen, Trouble::NobodyOpen, Action::AskMove),
        (NotOpen, Trouble::NobodyOpen, Action::AskMove),
        (NoDiscovery, Trouble::SearchOff, Action::OtherNetwork(true)),
        (WrongDevice, Trouble::WrongDevice, again.clone()),
        (WrongCode, Trouble::WrongCode, Action::AskMove),
        (Interrupted, Trouble::Interrupted, Action::AskMove),
        (Refused, Trouble::Refused, Action::AskStartOver),
        (NotPossible, Trouble::JoinImpossible, again),
    ] {
        let mut app = moving(None);
        assert_eq!(fail_to_join(&mut app, problem), []);
        app.answer(Purpose::Refresh, status(GroupReport::None));
        assert_eq!(app.troubles(), [trouble]);
        assert!(app.says(Text::MoveLeft) && app.says(Text::MoveFirst));
        // Whether the code has been used or not, it is not entered again by itself.
        app.now += Duration::from_secs(5);
        assert_eq!(app.handle(Input::Tick), []);
        // There is no way back.
        app.act(Action::Dismiss);
        assert_eq!(*app.page(), Page::Moving);

        let effects = app.act(way_out.clone());
        assert_eq!(app.troubles(), []);
        match way_out {
            Action::JoinAgain => {
                assert_eq!(effects, [move_request(None)]);
                fail_to_join(&mut app, problem);
            }
            Action::OtherNetwork(_) => {
                assert!(app.says(Text::JoinOtherHow));
                app.act(Action::OtherNetwork(false));
            }
            Action::AskStartOver => {
                assert_eq!(*app.page(), Page::StartingOver);
                app.act(Action::Dismiss);
            }
            _ => assert!(app.says(Text::CodeLabel)),
        }
        assert_eq!(app.typing(Action::Join, &[("code", "1")]), []);
        assert_eq!(app.troubles(), [Trouble::CodeInvalid]);
        let effects = app.typing(Action::Join, &[("code", "012345")]);
        assert_eq!(effects, [move_request(None)]);
        app.answer(Purpose::Join, Response::Paired(device(2)));
        app.answer(Purpose::Refresh, status(GroupReport::Member));
        assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    }
}

/// The background service has just started and may not be connected to the internet yet.
#[test]
fn a_device_that_does_not_answer_right_after_the_start_is_tried_again_for_a_minute() {
    let peer = Some(PeerAddr::from(device(2)));
    let mut app = moving(peer);
    let mut attempts = 1;
    loop {
        // Each one takes as long as it may.
        app.now += Duration::from_secs(10);
        assert_eq!(fail_to_join(&mut app, JoinProblem::Unreachable), []);
        if !app.troubles().is_empty() {
            break;
        }
        assert!(app.says(Text::JoinRunning));
        assert_eq!(app.handle(Input::Tick), []);
        app.now += Duration::from_secs(2);
        assert_eq!(app.handle(Input::Tick), [move_request(peer)]);
        assert_eq!(app.handle(Input::Tick), []);
        attempts += 1;
    }
    assert_eq!(attempts, 4);
    assert!(app.now <= NOW + Duration::from_secs(60));
    assert_eq!(app.troubles(), [Trouble::Unreachable]);
    assert!(app.says(Text::MoveLeft));
    app.now += Duration::from_secs(60);
    assert_eq!(app.handle(Input::Tick), []);
    // The user can still do that.
    assert_eq!(app.act(Action::JoinAgain), [move_request(peer)]);
}

#[test]
fn a_background_service_that_ends_while_joining_is_a_failure() {
    let mut app = moving(None);
    app.refuse(Purpose::Join);
    app.refuse(Purpose::JoinProblem);
    assert_eq!(app.troubles(), [Trouble::RequestFailed]);
    assert!(app.says(Text::MoveLeft));
}

#[test]
fn whoever_has_left_can_also_start_with_this_computer() {
    let mut app = moving(None);
    fail_to_join(&mut app, JoinProblem::WrongCode);
    let name = Some(DeviceName::new("own name").unwrap());
    let init = Command::Init { name };
    assert_eq!(app.act(Action::Found), command(Purpose::Found, init));
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(*app.page(), Page::Moving);
    app.answer(Purpose::Found, Response::Done);
    assert_eq!(*app.page(), Page::Adding);
    app.act(Action::EndAdding);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
}

#[test]
fn a_computer_that_was_removed_can_move_as_well() {
    let mut app = App::running(service());
    app.answer(Purpose::Refresh, status(GroupReport::Revoked));
    assert_eq!(app.troubles(), [Trouble::Removed]);
    assert!(app.says(Text::MoveStart) && app.says(Text::StartOver));
    app.act(Action::AskMove);
    assert!(app.says(Text::MoveRemoved) && !app.says(Text::MoveWhat));
    let effects = app.typing(Action::Move, &[("code", "012345")]);
    assert_eq!(effects, [Effect::StartOver]);
}

#[test]
fn only_a_computer_that_is_set_up_can_move() {
    let mut app = App::fresh();
    app.act(Action::AskMove);
    assert_eq!(*app.page(), Page::Setup(Step::Welcome));
    app.answer(Purpose::Refresh, status(GroupReport::Joining(device(2))));
    app.act(Action::AskMove);
    assert_eq!(*app.page(), Page::Tab(Tab::Recent));
}

/// The window can be closed at any time, and the rest goes on.
#[test]
fn closing_the_window_does_not_stop_a_move() {
    let mut app = about_to_move();
    app.typing(Action::Move, &[("code", "012345")]);
    app.handle(Input::Closed);
    assert_eq!(*app.page(), Page::Closing);
    app.handle(Input::StartedOver(Ok(())));
    let effects = app.handle(connected());
    assert_eq!(effects.last(), Some(&move_request(None)));
    app.answer(Purpose::Refresh, status(GroupReport::None));
    app.answer(Purpose::Join, Response::Paired(device(2)));
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(*app.page(), Page::Closing);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
}

#[test]
fn a_device_set_up_elsewhere_ends_the_move() {
    let mut app = moving(None);
    fail_to_join(&mut app, JoinProblem::NobodyFound);
    app.answer(Purpose::Refresh, status(GroupReport::Member));
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
}

/// Paired, but the other computer was turned off before it could send the list.
#[test]
fn a_list_that_does_not_come_is_not_waited_for_without_end() {
    let mut app = moving(None);
    app.answer(Purpose::Join, Response::Paired(device(2)));
    app.answer(Purpose::Refresh, status(GroupReport::Joining(device(2))));
    app.handle(Input::Tick);
    assert_eq!(*app.page(), Page::Moving);
    app.now += Duration::from_secs(60);
    app.handle(Input::Tick);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    assert!(app.says(Text::StateJoiningHint) && !app.says(Text::MoveDone));
}

// ---- window

#[test]
fn closing_only_hides_and_says_so_once() {
    let mut app = App::running(service());
    app.act(Action::Go(Tab::Devices));
    assert_eq!(app.handle(Input::Closed), []);
    assert!(app.says(Text::NoticeClosedBody));
    let effects = app.act(Action::Dismiss);
    assert_eq!(effects, [Effect::RememberClosing, Effect::HideWindow]);
    assert_eq!(*app.page(), Page::Tab(Tab::Devices));
    assert_eq!(app.handle(Input::Closed), [Effect::HideWindow]);
    assert_eq!(app.handle(Input::Visited), [Effect::ShowWindow]);
}

#[test]
fn quitting_says_what_ends_before_it_does() {
    for (seen, text) in [(OWN, Text::QuitOwn), (service(), Text::QuitService)] {
        let mut app = App::running(seen);
        assert_eq!(app.act(Action::AskQuit), [Effect::ShowWindow]);
        assert!(app.says(text));
        app.act(Action::Dismiss);
        assert_eq!(*app.page(), Page::Tab(Tab::Recent));
        app.act(Action::AskQuit);
        assert_eq!(app.act(Action::Quit), [Effect::Quit]);
    }
}

/// Otherwise the only way out of the question would be to say yes.
#[test]
fn closing_the_window_during_a_question_leads_back_to_it_and_out_of_it() {
    let mut app = App::running(service());
    app.act(Action::Go(Tab::Settings));
    app.act(Action::AskStartOver);
    app.handle(Input::Closed);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::StartingOver);
    app.act(Action::AskQuit);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::StartingOver);
    app.act(Action::Dismiss);
    assert_eq!(*app.page(), Page::Tab(Tab::Settings));
}

// ---- notifications

fn notes(effects: &[Effect]) -> Vec<&str> {
    let notes = effects.iter().filter_map(|effect| match effect {
        Effect::Notify { title, .. } => Some(title.as_str()),
        _ => None,
    });
    notes.collect()
}

#[test]
fn only_new_events_cause_notifications() {
    let mut app = App::running(service());
    app.handle(Input::Connected {
        events: 7,
        seen: service(),
    });
    // Those before the connection are the business of the background service.
    let events = vec![joined(5), joined(6)];
    assert_eq!(app.answer(Purpose::Refresh, Response::Events(events)), []);
    let events = vec![joined(6), joined(7)];
    let effects = app.answer(Purpose::Refresh, Response::Events(events.clone()));
    assert_eq!(notes(&effects), ["New device"]);
    assert_eq!(app.answer(Purpose::Refresh, Response::Events(events)), []);
}

#[test]
fn the_same_events_as_those_of_the_background_service_are_told() {
    let mut app = App::running(service());
    let events = samples().events().into_iter();
    let events = events.map(|event| LoggedEvent {
        number: event.number + 100,
        ..event
    });
    let effects = app.answer(Purpose::Refresh, Response::Events(events.collect()));
    let expected = [
        "New device",
        "Warning: a removed device added another one",
        "A device was removed",
        "A device could not be added",
        "A device could not be added",
    ];
    assert_eq!(notes(&effects), expected);
    // The others within a minute have to wait.
    assert_eq!(notes(&app.handle(Input::Tick)), [""; 0]);
    app.now += Duration::from_secs(61);
    let effects = app.handle(Input::Tick);
    assert_eq!(notes(&effects), ["More has happened"]);
    assert_eq!(notes(&app.handle(Input::Tick)), [""; 0]);
}

/// The background service tries to connect every minute.
#[test]
fn another_version_is_told_once_a_day() {
    for (is_repeated, expected) in [
        (false, vec!["A device uses a different version of rclinc"]),
        (true, vec![]),
    ] {
        let mut app = App::running(service());
        let kind = EventKind::OtherVersion {
            device: DeviceLabel {
                id: device(2),
                name: None,
            },
            gap: VersionGap::Other,
            is_repeated,
        };
        let events = Response::Events(vec![event(100, kind)]);
        let effects = app.answer(Purpose::Refresh, events);
        assert_eq!(notes(&effects), expected);
    }
}

#[test]
fn the_download_page_is_opened_without_saying_which() {
    let mut app = App::running(service());
    assert_eq!(app.act(Action::Download), [Effect::OpenDownloads]);
    assert_eq!(app.handle(Input::NoBrowser("no".to_owned())), []);
    assert_eq!(app.troubles(), [Trouble::NoBrowser]);
}

#[test]
fn notifications_can_be_turned_off() {
    let mut app = App::running(service());
    let settings = Settings {
        notify: false,
        ..Settings::default()
    };
    app.handle(Input::Saved(Change::Notify(false), Ok(settings)));
    let events = Response::Events(vec![joined(100)]);
    assert_eq!(app.answer(Purpose::Refresh, events), []);
}

#[test]
fn if_notifications_do_not_work_the_background_service_takes_over() {
    let mut app = App::running(service());
    let effects = app.answer(Purpose::Refresh, Response::Events(vec![joined(100)]));
    assert!(matches!(effects[..], [Effect::Notify { event: 100, .. }]));
    let effects = app.handle(Input::NoteFailed { event: 100 });
    assert_eq!(effects, [Effect::LetNotify { event: 100 }]);
    let effects = app.answer(Purpose::Refresh, Response::Events(vec![joined(101)]));
    assert_eq!(effects, []);
    // After the next connection, it is worth another try.
    app.handle(Input::Connected {
        events: 102,
        seen: service(),
    });
    let effects = app.answer(Purpose::Refresh, Response::Events(vec![joined(102)]));
    assert_eq!(notes(&effects), ["New device"]);
}

#[test]
fn being_removed_is_told_once() {
    let mut app = App::running(service());
    let label = |number| DeviceLabel {
        id: device(number),
        name: None,
    };
    let events = vec![
        event(
            100,
            EventKind::DeviceRevoked {
                device: label(1),
                issuer: label(2),
            },
        ),
        event(101, EventKind::ThisDeviceRevoked),
    ];
    let effects = app.answer(Purpose::Refresh, Response::Events(events));
    assert_eq!(notes(&effects), ["This computer was removed"]);
}

#[test]
fn an_expired_code_is_not_offered_any_more() {
    let mut app = App::running(service());
    app.act(Action::Add);
    app.answer(Purpose::Code, Response::PairingCode(code("012345")));
    app.now += Duration::from_secs(4 * 60);
    assert!(app.says(Text::AddHow));
    app.now += Duration::from_secs(60);
    assert_eq!(app.troubles(), [Trouble::CodeExpired]);
    assert!(
        !serde_json::to_string(&app.model.view(app.now))
            .unwrap()
            .contains("012 345")
    );
}

// ---- new versions

fn version(text: &str) -> Option<Version> {
    Some(text.parse().unwrap())
}

/// Whether GitHub is asked.
fn asks(effects: &[Effect]) -> bool {
    effects.contains(&Effect::FindUpdate)
}

const HOUR: Duration = Duration::from_secs(60 * 60);

/// The version in these tests is 1.2.3.
fn told_about(number: &str) -> App {
    let mut app = App::running(service());
    assert!(asks(&app.handle(Input::Tick)));
    app.handle(Input::Newest(Ok(version(number))));
    app
}

#[test]
fn a_new_version_is_looked_for_once_a_day() {
    let mut app = App::running(service());
    let effects = app.handle(Input::Tick);
    let [Effect::RememberUpdates(updates), Effect::FindUpdate] = effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(updates.asked, Some(NOW.as_secs()));
    // Neither while waiting for the answer, nor after a failure.
    assert_eq!(app.handle(Input::Tick), []);
    assert_eq!(app.handle(Input::Newest(Err(NoAnswer::Offline))), []);
    assert_eq!(app.handle(Input::Tick), []);
    app.now += 24 * HOUR - Duration::from_secs(1);
    assert_eq!(app.handle(Input::Tick), []);
    app.now += Duration::from_secs(1);
    assert!(asks(&app.handle(Input::Tick)));
}

#[test]
fn a_restart_does_not_ask_again() {
    let samples = samples();
    let start = |asked: Duration| {
        let around = Surroundings {
            updates: Updates {
                asked: Some(asked.as_secs()),
                ..Updates::default()
            },
            ..samples.surroundings()
        };
        let mut app = App::new(Model::start(around, Ok(Settings::default())).0);
        app.handle(Input::Connected {
            events: 0,
            seen: service(),
        });
        let status = Response::Status(Box::new(samples.status()));
        app.answer(Purpose::Refresh, status);
        app
    };
    assert_eq!(start(NOW - HOUR).handle(Input::Tick), []);
    assert!(asks(&start(NOW - 24 * HOUR).handle(Input::Tick)));
    // The clock was wrong.
    assert!(asks(&start(NOW + HOUR).handle(Input::Tick)));
    let mut app = start(NOW - Duration::from_secs(59));
    assert_eq!(app.act(Action::CheckUpdate), []);
}

#[test]
fn nothing_is_asked_before_the_setup_is_over() {
    assert_eq!(App::fresh().handle(Input::Tick), []);
    // Set up, but the user is still being shown around.
    let mut waiting = App::fresh();
    waiting.act(Action::Setup(Step::Done));
    waiting.answer(
        Purpose::Refresh,
        Response::Status(Box::new(samples().status())),
    );
    assert_eq!(waiting.handle(Input::Tick), []);
    waiting.act(Action::Finish);
    assert!(asks(&waiting.handle(Input::Tick)));
    // Without the background service, it is no time for that.
    let mut lost = App::running(service());
    lost.lose(Loss::NotRunning, service());
    assert!(!asks(&lost.handle(Input::Tick)));
}

#[test]
fn only_the_button_asks_if_the_user_wants_no_automatic_search() {
    for settings in [
        Settings {
            check_updates: false,
            ..Settings::default()
        },
        Settings {
            local_only: true,
            ..Settings::default()
        },
    ] {
        let mut app = App::running(service());
        app.handle(Input::Saved(Change::CheckUpdates(false), Ok(settings)));
        app.now += 48 * HOUR;
        assert_eq!(app.handle(Input::Tick), []);
        assert!(asks(&app.act(Action::CheckUpdate)));
    }
    // Nobody knows what somebody has written there.
    let around = samples().surroundings();
    let mut app = App::new(Model::start(around, Err("no".to_owned())).0);
    app.handle(Input::Connected {
        events: 0,
        seen: service(),
    });
    app.answer(
        Purpose::Refresh,
        Response::Status(Box::new(samples().status())),
    );
    assert_eq!(app.handle(Input::Tick), []);
}

#[test]
fn the_button_asks_at_most_once_a_minute() {
    let mut app = App::running(service());
    app.handle(Input::Tick);
    app.handle(Input::Newest(Ok(version("1.2.3"))));
    app.now += HOUR;
    assert!(asks(&app.act(Action::CheckUpdate)));
    // While it is waiting, and after that.
    assert_eq!(app.act(Action::CheckUpdate), []);
    app.handle(Input::Newest(Err(NoAnswer::Offline)));
    app.now += Duration::from_secs(59);
    assert_eq!(app.act(Action::CheckUpdate), []);
    app.now += Duration::from_secs(1);
    assert!(asks(&app.act(Action::CheckUpdate)));
}

/// Somebody who has not asked does not have to know.
#[test]
fn only_whoever_presses_the_button_sees_why_it_has_failed() {
    let mut app = App::running(service());
    app.act(Action::Go(Tab::Settings));
    app.handle(Input::Tick);
    app.handle(Input::Newest(Err(NoAnswer::Offline)));
    assert_eq!(app.troubles(), []);
    app.now += HOUR;
    app.act(Action::CheckUpdate);
    app.handle(Input::Newest(Err(NoAnswer::TooMany)));
    assert_eq!(app.troubles(), [Trouble::UpdateLimit]);
    app.act(Action::Go(Tab::Recent));
    app.act(Action::Go(Tab::Settings));
    assert_eq!(app.troubles(), []);
    // The button also counts for a request that is already on its way.
    app.now += 24 * HOUR;
    assert!(asks(&app.handle(Input::Tick)));
    app.act(Action::CheckUpdate);
    app.handle(Input::Newest(Err(NoAnswer::Offline)));
    assert_eq!(app.troubles(), [Trouble::UpdateOffline]);
}

#[test]
fn invariant_s18_each_new_version_is_told_once_and_only_by_its_number() {
    let mut app = App::running(service());
    let mut find = |number: &str| {
        app.now += 24 * HOUR;
        assert!(asks(&app.handle(Input::Tick)));
        app.handle(Input::Newest(Ok(version(number))))
    };
    for old in ["1.2.2", "1.2.3"] {
        assert_eq!(notes(&find(old)), [""; 0]);
    }
    let effects = find("1.2.4");
    let [
        Effect::RememberUpdates(updates),
        Effect::Notify { title, body, .. },
    ] = &effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(updates.told, version("1.2.4"));
    assert_eq!(title, "There is a new version of rclinc");
    let expected = "Version 1.2.4 is available. Open rclinc to download it.";
    assert_eq!(body, expected);
    assert_eq!(notes(&find("1.2.4")), [""; 0]);
    assert_eq!(notes(&find("1.3.0")).len(), 1);
    // Whoever has pressed the button is looking at it.
    app.now += HOUR;
    app.act(Action::CheckUpdate);
    let effects = app.handle(Input::Newest(Ok(version("1.4.0"))));
    assert_eq!(notes(&effects), [""; 0]);
}

#[test]
fn a_new_version_respects_the_setting_for_notifications() {
    let mut app = App::running(service());
    let settings = Settings {
        notify: false,
        ..Settings::default()
    };
    app.handle(Input::Saved(Change::Notify(false), Ok(settings)));
    app.handle(Input::Connected {
        events: 0,
        seen: service(),
    });
    assert!(asks(&app.handle(Input::Tick)));
    let effects = app.handle(Input::Newest(Ok(version("1.2.4"))));
    assert!(matches!(effects[..], [Effect::RememberUpdates(_)]));
}

#[test]
fn a_skipped_version_does_not_come_back_but_the_next_one_does() {
    let is_shown = |app: &App| {
        let blocks = app.model.view(app.now).blocks;
        matches!(blocks.first(), Some(Block::Notice { .. }))
    };
    let mut app = told_about("1.2.4");
    assert!(is_shown(&app));
    let effects = app.act(Action::SkipUpdate);
    assert!(matches!(
        effects[..],
        [Effect::RememberUpdates(Updates { skipped, .. })] if skipped == version("1.2.4")
    ));
    assert!(!is_shown(&app));
    for (number, expected) in [("1.2.4", false), ("1.2.5", true)] {
        app.now += 24 * HOUR;
        assert!(asks(&app.handle(Input::Tick)));
        let effects = app.handle(Input::Newest(Ok(version(number))));
        assert_eq!(notes(&effects).len(), usize::from(expected));
        assert_eq!(is_shown(&app), expected, "{number}");
    }
}

/// What is not a usual version number is no new version.
#[test]
fn an_answer_without_a_version_changes_nothing_on_the_pages() {
    let mut app = App::running(service());
    app.handle(Input::Tick);
    let before = app.model.view(app.now);
    let effects = app.handle(Input::Newest(Ok(None)));
    assert!(matches!(effects[..], [Effect::RememberUpdates(_)]));
    assert_eq!(app.model.view(app.now), before);
}

#[test]
fn invariant_s21_only_times_and_versions_are_remembered() {
    let mut app = told_about("1.2.4");
    let effects = app.act(Action::SkipUpdate);
    let [Effect::RememberUpdates(updates)] = &effects[..] else {
        panic!("{effects:?}");
    };
    let expected = serde_json::json!({
        "asked": NOW.as_secs(),
        "newest": "1.2.4",
        "skipped": "1.2.4",
        "told": "1.2.4",
    });
    assert_eq!(serde_json::to_value(updates).unwrap(), expected);
}

fn thumbnail_of(hash: &str) -> Effect {
    let selection = Selection::Hash(hash.parse().unwrap());
    Effect::Ask(
        Purpose::Thumbnail(hash.to_owned()),
        Request::Thumbnail(selection),
    )
}

fn thumbnails(effects: &[Effect]) -> Vec<&Effect> {
    let is_one = |effect: &&Effect| matches!(effect, Effect::Ask(Purpose::Thumbnail(_), _));
    effects.iter().filter(is_one).collect()
}

fn picture() -> Response {
    Response::Thumbnail(Some(Thumbnail(samples::picture())))
}

/// Images that are all here.
fn images() -> Vec<HistoryReport> {
    let mut images = samples().images();
    for copy in &mut images {
        copy.image.as_mut().unwrap().state = ImageState::Here;
    }
    images
}

#[test]
fn pictures_are_asked_for_one_after_the_other_and_only_when_they_are_shown() {
    let mut app = App::running(service());
    let images = images();
    let effects = app.answer(Purpose::Refresh, Response::History(images.clone()));
    assert_eq!(effects, [thumbnail_of(&images[0].hash)]);
    // Not again, whatever else happens.
    assert!(thumbnails(&app.handle(Input::Tick)).is_empty());
    let effects = app.answer(Purpose::Thumbnail(images[0].hash.clone()), picture());
    assert_eq!(effects, [thumbnail_of(&images[1].hash)]);

    // Another page needs none, and a window that is closed neither.
    app.act(Action::Go(Tab::Devices));
    let next = Purpose::Thumbnail(images[1].hash.clone());
    assert_eq!(app.answer(next, picture()), []);
    app.act(Action::Dismiss);
    let effects = app.act(Action::Go(Tab::Recent));
    assert_eq!(effects, [thumbnail_of(&images[2].hash)]);
    app.handle(Input::Closed);
    app.act(Action::Dismiss);
    // One that cannot be made is not asked for again.
    let refused = Purpose::Thumbnail(images[2].hash.clone());
    assert_eq!(app.refuse(refused), []);
    let effects = app.act(Action::Open);
    assert_eq!(effects, [Effect::ShowWindow, thumbnail_of(&images[3].hash)]);
    let effects = app.answer(Purpose::Thumbnail(images[3].hash.clone()), picture());
    assert_eq!(effects, []);

    let view = app.model.view(app.now);
    let shown = images.iter().map(|copy| view.picture(&copy.hash).is_some());
    assert_eq!(shown.collect::<Vec<_>>(), [true, true, false, true]);
}

#[test]
fn nothing_shows_a_hidden_image_before_the_user_asks_for_it() {
    let mut app = App::running(service());
    let images = images();
    app.answer(Purpose::Refresh, Response::History(images.clone()));
    let settings = Settings {
        hide_previews: true,
        ..Settings::default()
    };
    let saved = Input::Saved(Change::HidePreviews(true), Ok(settings));
    assert!(thumbnails(&app.handle(saved)).is_empty());
    // This one was on its way.
    let first = Purpose::Thumbnail(images[0].hash.clone());
    assert_eq!(app.answer(first.clone(), picture()), []);
    let has_picture = |app: &App| app.model.view(app.now).picture(&images[0].hash).is_some();
    assert!(!has_picture(&app));

    let effects = app.act(Action::Reveal(images[0].hash.clone()));
    assert_eq!(effects, [thumbnail_of(&images[0].hash)]);
    assert_eq!(app.answer(first, picture()), []);
    assert!(has_picture(&app));
    app.act(Action::Go(Tab::Recent));
    assert!(!has_picture(&app));
}

#[test]
fn an_image_on_another_device_is_copied_as_soon_as_it_is_here() {
    for (outcome, message, trouble) in [
        (ImageState::Here, Some(Text::EntryCopied), None),
        (ImageState::Available, None, Some(Trouble::ImageGone)),
        (ImageState::Unavailable, None, Some(Trouble::ImageGone)),
    ] {
        let mut app = App::running(service());
        let mut images = samples().images();
        app.answer(Purpose::Refresh, Response::History(images.clone()));
        let hash = images[2].hash.clone();
        let selection = Selection::Hash(hash.parse().unwrap());
        let effects = app.act(Action::Copy(hash.clone()));
        assert_eq!(effects, command(Purpose::Copy, Command::Copy(selection)));
        // An older answer still says that it is somewhere else.
        app.answer(Purpose::Refresh, Response::History(images.clone()));
        let length = images[2].length;
        app.answer(Purpose::Copy, Response::Fetching { length, hash });
        assert!(app.says(Text::EntryComing) && app.troubles().is_empty());
        images[2].image.as_mut().unwrap().state = ImageState::Fetching { percent: 50 };
        app.answer(Purpose::Refresh, Response::History(images.clone()));
        assert!(app.says(Text::EntryComing) && !app.says(Text::EntryCopied));

        images[2].image.as_mut().unwrap().state = outcome;
        app.answer(Purpose::Refresh, Response::History(images.clone()));
        assert_eq!(app.says(Text::EntryCopied), message.is_some());
        assert_eq!(app.troubles(), trouble.into_iter().collect::<Vec<_>>());
        // Only once.
        app.act(Action::Dismiss);
        app.answer(Purpose::Refresh, Response::History(images));
        assert!(app.troubles().is_empty() && !app.says(Text::EntryCopied));
    }
}

#[test]
fn an_image_that_nobody_has_is_not_confused_with_a_text() {
    let mut app = App::running(service());
    let copies = [samples().images(), samples().copies(true)].concat();
    app.answer(Purpose::Refresh, Response::History(copies.clone()));
    for (number, trouble) in [(2, Trouble::ImageGone), (4, Trouble::EntryGone)] {
        app.act(Action::Copy(copies[number].hash.clone()));
        app.refuse(Purpose::Copy);
        assert_eq!(app.troubles(), [trouble]);
    }
}

#[test]
fn the_switch_for_images_restarts_the_background_service() {
    let mut app = App::running(service());
    let effects = app.act(Action::SetImages(false));
    assert_eq!(effects, [Effect::Save(Change::Images(false))]);
    let settings = Settings {
        images: false,
        ..Settings::default()
    };
    let effects = app.handle(Input::Saved(Change::Images(false), Ok(settings)));
    assert_eq!(effects, [Effect::Restart(Owner::System)]);
}
