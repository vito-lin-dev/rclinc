//! What is different on a phone.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use rclinc_client::{GroupReport, Response, StatusReport};
use rclinc_core::DeviceName;
use rclinc_ui_model::{
    Action, Change, Clip, Effect, Fields, Grant, Input, Language, Loss, Model, Outcome, Owner,
    Page, Permit, Phone, Platform, Purpose, Seen, Settings, Step, Tab, receipt, samples,
};
use serde_json::Value;

const BY_APP: Seen = Seen {
    installed: Some(false),
    program: None,
    own: true,
};

fn samples(language: Language) -> samples::Samples {
    samples::Samples {
        language,
        platform: Platform::Android,
        name: DeviceName::new("one").unwrap(),
        texts: vec!["first".to_owned()],
        reason: "reason".to_owned(),
    }
}

/// All text in a part of a view.
fn texts(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(parts) => parts.iter().for_each(|part| texts(part, found)),
        Value::Object(parts) => {
            let parts = parts.iter().filter(|(name, _)| *name != "action");
            parts.for_each(|(_, part)| texts(part, found));
        }
        _ => {}
    }
}

#[test]
fn nothing_speaks_of_a_computer_that_is_none() {
    const WRONG: [&str; 18] = [
        "this computer",
        "other computer",
        "another computer",
        "new computer",
        "one computer",
        "background service",
        "window",
        "menu bar",
        "taskbar",
        "log in",
        "log out",
        "quit",
        "gnome",
        "電腦上",
        "這台電腦",
        "背景服務",
        "視窗",
        "登入",
    ];
    // The very first device may well be a computer.
    const RIGHT: [&str; 1] = ["如果已經在電腦上設定過 rclinc"];
    let mut problems = Vec::new();
    for language in [Language::English, Language::Chinese] {
        for (name, model) in samples(language).all() {
            let view = serde_json::to_value(model.view(samples::NOW)).unwrap();
            let mut found = Vec::new();
            texts(&view, &mut found);
            for text in found {
                let mut rest = text.to_lowercase();
                for right in RIGHT {
                    rest = rest.replace(right, "");
                }
                if let Some(word) = WRONG.iter().find(|word| rest.contains(**word)) {
                    problems.push(format!("{name}: {word}: {text}"));
                }
            }
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn nothing_can_be_chosen_that_a_phone_does_not_have() {
    const MISSING: [&str; 9] = [
        "SetLogin",
        "TakeLogin",
        "PlanLogin",
        "AskQuit",
        "AskReplace",
        "AskRemoveExtension",
        "EnableExtension",
        "AskLogOut",
        "\"Open\"",
    ];
    for (name, model) in samples(Language::English).all() {
        let view = serde_json::to_string(&model.view(samples::NOW)).unwrap();
        for missing in MISSING {
            assert!(!view.contains(missing), "{missing} in {name}");
        }
    }
}

#[test]
fn the_first_setup_starts_rclinc_and_has_no_step_for_the_login() {
    let samples = samples(Language::English);
    let mut around = samples.surroundings();
    around.is_new = true;
    let (mut model, _) = Model::start(around, Ok(Settings::default()));
    let now = samples::NOW;
    let waiting = model.handle(Input::NoConnection(Loss::NotRunning, BY_APP), now);
    assert_eq!(waiting, [Effect::Connect { later: true }]);
    assert_eq!(*model.page(), Page::Setup(Step::Welcome));

    let act = |action| Input::Act(action, Fields::new());
    let connect = model.handle(act(Action::Setup(Step::Name)), now);
    assert_eq!(connect, [Effect::Connect { later: false }]);
    let start = model.handle(Input::NoConnection(Loss::NotRunning, BY_APP), now);
    assert_eq!(start, [Effect::Start(Owner::Interface)]);
    let connected = Input::Connected {
        events: 0,
        seen: BY_APP,
    };
    model.handle(connected, now);
    let status = StatusReport {
        group: GroupReport::None,
        ..samples.status()
    };
    let status = Response::Status(Box::new(status));
    model.handle(Input::Answered(Purpose::Refresh, Ok(status)), now);

    model.handle(act(Action::Setup(Step::Join)), now);
    let code = Fields::from([("code".to_owned(), "123456".to_owned())]);
    model.handle(Input::Act(Action::Join, code), now);
    let paired = Response::Paired(samples::device(2));
    model.handle(Input::Answered(Purpose::Join, Ok(paired)), now);
    assert_eq!(*model.page(), Page::Setup(Step::Done));
}

fn connected(change: impl FnOnce(&mut Settings)) -> Model {
    let mut settings = Settings::default();
    change(&mut settings);
    let samples = samples(Language::English);
    let (mut model, _) = Model::start(samples.surroundings(), Ok(settings));
    let status = Response::Status(Box::new(samples.diagnosis("").status));
    for input in [
        Input::Connected {
            events: 0,
            seen: BY_APP,
        },
        Input::Answered(Purpose::Refresh, Ok(status)),
    ] {
        model.handle(input, samples::NOW);
    }
    model
}

fn with(clip: Option<Clip>) -> Input {
    Input::Phone(Phone {
        clip,
        ..Phone::default()
    })
}

fn act(model: &mut Model, action: Action) -> Vec<Effect> {
    model.handle(Input::Act(action, Fields::new()), samples::NOW)
}

fn shown(model: &Model) -> String {
    serde_json::to_string(&model.view(samples::NOW)).unwrap()
}

#[test]
fn the_clipboard_is_only_read_when_the_user_wants_that() {
    let mut model = connected(|_| {});
    assert!(!shown(&model).contains("Send clipboard"));
    assert_eq!(model.handle(with(Some(Clip::Sendable)), samples::NOW), []);
    assert!(shown(&model).contains("Send clipboard"));
    assert_eq!(
        act(&mut model, Action::SendClipboard),
        [Effect::SendClipboard]
    );
    model.handle(Input::Sent(Outcome::Sent(2)), samples::NOW);
    model.handle(with(None), samples::NOW);
    let view = shown(&model);
    assert!(view.contains("Sent to 2 devices."), "{view}");
    assert!(!view.contains("Send clipboard"), "{view}");
    assert_eq!(act(&mut model, Action::SendClipboard), []);

    // The source does not want that, and the page says why there is no button.
    model.handle(with(Some(Clip::Private)), samples::NOW);
    let view = shown(&model);
    assert!(view.contains("marked it as private"), "{view}");
    assert!(!view.contains("Send clipboard"), "{view}");
    assert_eq!(act(&mut model, Action::SendClipboard), []);
}

#[test]
fn opening_the_app_sends_only_if_that_is_turned_on() {
    let mut model = connected(|settings| settings.send_on_open = true);
    let sends = [Effect::SendClipboard];
    assert_eq!(
        model.handle(with(Some(Clip::Sendable)), samples::NOW),
        sends
    );
    // Something else may change meanwhile.
    assert_eq!(model.handle(with(Some(Clip::Sendable)), samples::NOW), []);
    model.handle(with(None), samples::NOW);
    assert_eq!(model.handle(with(Some(Clip::Private)), samples::NOW), []);
    model.handle(with(None), samples::NOW);
    assert_eq!(
        model.handle(with(Some(Clip::Sendable)), samples::NOW),
        sends
    );
}

#[test]
fn staying_connected_shows_a_notification_and_nothing_else_does() {
    let model = connected(|_| {});
    assert_eq!(model.tray(samples::NOW).notice, None);
    let mut model = connected(|settings| settings.keep_connected = true);
    let notice = model.tray(samples::NOW).notice.unwrap();
    assert_eq!(notice.title, "rclinc stays connected");
    assert_eq!(notice.body, "Connected to 1 device");
    // Without a connection, it goes on.
    model.handle(Input::NoConnection(Loss::NotRunning, BY_APP), samples::NOW);
    assert!(model.tray(samples::NOW).notice.is_some());
    // A computer has none, whatever is in its settings.
    let computer = samples::Samples {
        platform: Platform::Linux,
        ..samples(Language::English)
    };
    for (name, model) in computer.all() {
        assert_eq!(model.tray(samples::NOW).notice, None, "{name}");
    }
}

#[test]
fn the_system_is_only_asked_about_notifications_for_staying_connected() {
    let mut model = connected(|_| {});
    let save = |on| Effect::Save(Change::KeepConnected(on));
    assert_eq!(act(&mut model, Action::SetKeep(true)), [save(true)]);
    let open = Input::Phone(Phone {
        permits: [(Permit::Notifications, Grant::Open)].into(),
        ..Phone::default()
    });
    assert_eq!(model.handle(open, samples::NOW), []);
    assert_eq!(
        act(&mut model, Action::SetKeep(true)),
        [save(true), Effect::AskPermit(Permit::Notifications)]
    );
    assert_eq!(act(&mut model, Action::SetKeep(false)), [save(false)]);
}

#[test]
fn whoever_shares_too_early_is_reminded_after_the_setup() {
    let all = samples(Language::English).all().into_iter();
    let mut early = all.filter(|(name, _)| name == "sending before the setup");
    let mut model = early.next().unwrap().1;
    let reminder = "send it again";
    act(&mut model, Action::Setup(Step::Name));
    assert!(shown(&model).contains(reminder));
    act(&mut model, Action::Setup(Step::Join));
    assert!(shown(&model).contains(reminder));
    act(&mut model, Action::Finish);
    act(&mut model, Action::Go(Tab::Settings));
    assert!(!shown(&model).contains(reminder));
}

/// The result of sharing in another app is not on the page, and never repeats what was shared
/// (S34).
#[test]
fn invariant_s34_a_receipt_only_tells_the_result() {
    for language in [Language::English, Language::Chinese] {
        let receipt = receipt(language, &Outcome::Failed("RCLINC_TEST_MARKER_".to_owned()));
        let text = format!("{} {}", receipt.title, receipt.body);
        assert!(!text.contains("RCLINC_TEST_MARKER_"), "{text}");
        assert_eq!(receipt.open, None);
    }
    let receipt = receipt(Language::English, &Outcome::NotSetUp);
    assert_eq!(receipt.open.as_deref(), Some("Set up rclinc"));
}
