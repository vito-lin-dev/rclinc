//! What is different on a phone.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use rclinc_client::{GroupReport, Response, StatusReport};
use rclinc_core::DeviceName;
use rclinc_ui_model::{
    Action, Effect, Fields, Input, Language, Loss, Model, Owner, Page, Platform, Purpose, Seen,
    Settings, Step, samples,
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
