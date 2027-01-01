//! What the user can do about the extension for GNOME, and what follows from it.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use rclinc_client::{ClipboardReport, GroupReport, Request, Response, StatusReport, Topic};
use rclinc_core::DeviceName;
use rclinc_ui_model::{
    Action, Block, Effect, Extension, Failure, Fields, Input, Language, Model, Owner, Page,
    Platform, Purpose, Seen, Settings, Step, Surroundings, Tab, Text, Trouble,
    samples::{NOW, Samples},
};

fn samples() -> Samples {
    Samples {
        language: Language::English,
        platform: Platform::Linux,
        name: DeviceName::new("laptop").unwrap(),
        texts: vec!["first".to_owned()],
        reason: "no".to_owned(),
    }
}

fn act(model: &mut Model, action: Action) -> Vec<Effect> {
    model.handle(Input::Act(action, Fields::new()), NOW)
}

fn says(model: &Model, text: Text) -> bool {
    let text = Language::English.text(text);
    format!("{:?}", model.view(NOW)).contains(text)
}

/// The problems on the page.
fn troubles(model: &Model) -> Vec<Trouble> {
    let blocks = model.view(NOW).blocks.into_iter();
    let what = blocks.filter_map(|block| match block {
        Block::Problem { what, fix, .. } => Some((what, fix)),
        _ => None,
    });
    what.map(|(what, fix)| {
        let mut all = Trouble::ALL.iter();
        let found = all.find(|trouble| {
            let texts = Language::English.trouble(**trouble);
            texts[0] == what.as_str() && texts[2] == fix.as_str()
        });
        *found.unwrap()
    })
    .collect()
}

fn case(wanted: &str) -> Extension {
    let mut cases = samples().extensions().into_iter();
    cases.find(|(name, _)| *name == wanted).unwrap().1
}

fn failed(trouble: Trouble) -> Result<(), Failure> {
    Err(Failure {
        trouble,
        details: "the reason".to_owned(),
    })
}

const EVERYTHING: [Action; 5] = [
    Action::AskRemoveExtension,
    Action::RemoveExtension,
    Action::EnableExtension,
    Action::AskLogOut,
    Action::LogOut,
];

#[test]
fn the_three_cases_are_told_apart_and_each_has_its_own_button() {
    for (name, trouble, action) in [
        ("login", Trouble::ExtensionLogin, Action::AskLogOut),
        (
            "covered",
            Trouble::ExtensionCovered,
            Action::AskRemoveExtension,
        ),
        ("off", Trouble::ExtensionOff, Action::EnableExtension),
        ("missing", Trouble::ExtensionMissing, Action::Download),
    ] {
        let model = samples().on_gnome(case(name));
        assert_eq!(troubles(&model), [trouble]);
        let view = model.view(NOW);
        let buttons = view.blocks.iter().find_map(|block| match block {
            Block::Problem { buttons, .. } => Some(buttons),
            _ => None,
        });
        let actions: Vec<_> = buttons.unwrap().iter().map(|it| &it.action).collect();
        assert_eq!(actions, [&action], "{name}");
    }
    // Logging in again does not help against an old copy, and the page says so.
    for (language, part) in [
        (Language::English, "Logging in again is not enough"),
        (Language::Chinese, "只重新登入不會改善"),
    ] {
        let [_, why, _] = language.trouble(Trouble::ExtensionCovered);
        assert!(why.contains(part), "{why}");
    }
}

/// The buttons say what happens before anything does.
#[test]
fn leaving_a_question_changes_nothing() {
    for (name, ask, question) in [
        (
            "covered",
            Action::AskRemoveExtension,
            Page::RemovingExtension,
        ),
        ("all off", Action::EnableExtension, Page::AllowingExtensions),
        ("login", Action::AskLogOut, Page::LoggingOut),
    ] {
        let mut model = samples().on_gnome(case(name));
        let before = (model.page().clone(), model.view(NOW));
        assert_eq!(act(&mut model, ask.clone()), []);
        assert_eq!(*model.page(), question);
        assert!(says(&model, Text::Cancel));
        assert_eq!(act(&mut model, Action::Dismiss), []);
        assert_eq!((model.page().clone(), model.view(NOW)), before, "{name}");

        // Closing the window is no yes, either.
        act(&mut model, ask);
        let effects = model.handle(Input::Closed, NOW);
        assert!(
            effects.iter().all(|it| matches!(it, Effect::HideWindow)),
            "{effects:?}"
        );
    }
}

/// Neither can a page that is out of date do anything by mistake.
#[test]
fn nothing_happens_without_a_question_or_if_it_makes_no_sense() {
    for (name, extension) in samples().extensions() {
        for action in EVERYTHING {
            let mut model = samples().on_gnome(extension.clone());
            let effects = act(&mut model, action.clone());
            let expected: &[Effect] = match (name, &action) {
                // It affects nothing else, and the button says what it does.
                ("off", Action::EnableExtension) => &[Effect::EnableExtension],
                _ => &[],
            };
            assert_eq!(effects, expected, "{name}: {action:?}");
            let asks = matches!(
                (name, &action),
                ("covered", Action::AskRemoveExtension)
                    | ("all off", Action::EnableExtension)
                    | ("login", Action::AskLogOut)
            );
            assert_eq!(*model.page() != Page::Tab(Tab::Recent), asks, "{name}");
        }
    }
    // On other computers, there is nothing at all.
    let mut model = samples().connected(samples().status(), Seen::default());
    for action in EVERYTHING {
        assert_eq!(act(&mut model, action), []);
        assert_eq!(*model.page(), Page::Tab(Tab::Recent));
    }
}

#[test]
fn an_old_copy_is_removed_after_a_yes_and_then_a_login_is_needed() {
    let mut model = samples().on_gnome(case("covered"));
    act(&mut model, Action::AskRemoveExtension);
    // The user sees what will be deleted.
    let Extension::Covered { path, .. } = case("covered") else {
        panic!();
    };
    assert!(format!("{:?}", model.view(NOW)).contains(&path));
    let effects = act(&mut model, Action::RemoveExtension);
    assert_eq!(effects, [Effect::RemoveExtension]);
    assert!(says(&model, Text::Working) && !says(&model, Text::Cancel));

    // It did not work, so the question is still there.
    let refused = Input::ExtensionRemoved(failed(Trouble::ExtensionNotRemoved));
    assert_eq!(model.handle(refused, NOW), []);
    assert_eq!(*model.page(), Page::RemovingExtension);
    assert_eq!(troubles(&model), [Trouble::ExtensionNotRemoved]);
    assert!(format!("{:?}", model.view(NOW)).contains("the reason"));

    let effects = act(&mut model, Action::RemoveExtension);
    assert_eq!(effects, [Effect::RemoveExtension]);
    model.handle(Input::Extension(Some(case("login"))), NOW);
    assert_eq!(model.handle(Input::ExtensionRemoved(Ok(())), NOW), []);
    assert_eq!(*model.page(), Page::Tab(Tab::Recent));
    assert!(says(&model, Text::RemoveExtensionDone));
    assert_eq!(troubles(&model), [Trouble::ExtensionLogin]);

    act(&mut model, Action::AskLogOut);
    assert!(says(&model, Text::LogOutWhat));
    assert_eq!(act(&mut model, Action::LogOut), [Effect::LogOut]);
    // The system asks now. If the user says no there, nothing has changed here.
    assert_eq!(model.handle(Input::LogoutAsked(Ok(())), NOW), []);
    assert_eq!(troubles(&model), [Trouble::ExtensionLogin]);
}

#[test]
fn a_copy_that_rclinc_must_not_remove_has_no_button_for_it() {
    let mut model = samples().on_gnome(case("kept"));
    assert_eq!(troubles(&model), [Trouble::ExtensionKept]);
    assert!(!says(&model, Text::FixRemoveExtension));
    assert_eq!(act(&mut model, Action::AskRemoveExtension), []);
    assert_eq!(act(&mut model, Action::RemoveExtension), []);
}

#[test]
fn after_turning_on_the_background_service_looks_again() {
    for (name, ways) in [("off", 1), ("all off", 2)] {
        let mut model = samples().on_gnome(case(name));
        let mut effects = Vec::new();
        for _ in 0..ways {
            assert_eq!(effects, []);
            effects = act(&mut model, Action::EnableExtension);
        }
        assert_eq!(effects, [Effect::EnableExtension]);
        model.handle(Input::Extension(Some(Extension::Works)), NOW);
        let effects = model.handle(Input::ExtensionEnabled(Ok(())), NOW);
        assert_eq!(effects, [Effect::Restart(Owner::System)]);
        assert_eq!(*model.page(), Page::Tab(Tab::Recent));
        assert!(says(&model, Text::ExtensionTurnedOn));
    }
    let mut model = samples().on_gnome(case("off"));
    act(&mut model, Action::EnableExtension);
    let refused = Input::ExtensionEnabled(failed(Trouble::ExtensionNotTurnedOn));
    assert_eq!(model.handle(refused, NOW), []);
    assert!(troubles(&model).contains(&Trouble::ExtensionNotTurnedOn));
}

#[test]
fn logging_out_that_does_not_start_is_explained() {
    let mut model = samples().on_gnome(case("login"));
    act(&mut model, Action::AskLogOut);
    act(&mut model, Action::LogOut);
    let refused = Input::LogoutAsked(failed(Trouble::LogoutFailed));
    model.handle(refused, NOW);
    assert_eq!(troubles(&model), [Trouble::LogoutFailed]);
    act(&mut model, Action::Dismiss);
    assert_eq!(*model.page(), Page::Tab(Tab::Recent));
}

/// The first setup on GNOME, or elsewhere.
fn fresh(needs_extension: bool) -> Model {
    let around = Surroundings {
        needs_extension,
        ..samples().surroundings()
    };
    let (mut model, _) = Model::start(around, Ok(Settings::default()));
    let seen = Seen {
        installed: Some(false),
        program: None,
        own: true,
    };
    model.handle(Input::Connected { events: 0, seen }, NOW);
    let status = StatusReport {
        group: GroupReport::None,
        clipboard: Some(ClipboardReport {
            backend: "x11".to_owned(),
            degraded: Some("gnome: not running".to_owned()),
        }),
        ..samples().status()
    };
    let status = Response::Status(Box::new(status));
    model.handle(Input::Answered(Purpose::Refresh, Ok(status)), NOW);
    model
}

#[test]
fn the_first_setup_turns_the_extension_on() {
    let mut model = fresh(true);
    model.handle(Input::Extension(Some(case("off"))), NOW);
    act(&mut model, Action::PlanLogin(false));
    act(&mut model, Action::TakeLogin);
    assert_eq!(*model.page(), Page::Setup(Step::Extension));
    assert_eq!(troubles(&model), [Trouble::ExtensionOff]);
    let effects = act(&mut model, Action::EnableExtension);
    assert_eq!(effects, [Effect::EnableExtension]);
    model.handle(Input::Extension(Some(Extension::Works)), NOW);
    let effects = model.handle(Input::ExtensionEnabled(Ok(())), NOW);
    assert_eq!(effects, [Effect::Restart(Owner::Interface)]);
    assert_eq!(*model.page(), Page::Setup(Step::Done));
}

#[test]
fn the_first_setup_has_this_step_only_if_it_is_needed() {
    for (needs, extension, step) in [
        (true, Some(case("login")), Step::Extension),
        (true, Some(case("covered")), Step::Extension),
        (true, Some(Extension::Works), Step::Done),
        (true, None, Step::Done),
        (false, None, Step::Done),
    ] {
        let mut model = fresh(needs);
        model.handle(Input::Extension(extension.clone()), NOW);
        act(&mut model, Action::TakeLogin);
        model.handle(Input::LoginChanged(Ok(())), NOW);
        act(&mut model, Action::PlanLogin(false));
        act(&mut model, Action::TakeLogin);
        assert_eq!(*model.page(), Page::Setup(step), "{extension:?}");
        // Nobody has to do it now.
        act(&mut model, Action::Setup(Step::Done));
        assert_eq!(*model.page(), Page::Setup(Step::Done));
    }
}

#[test]
fn a_question_during_the_first_setup_leads_back_to_it() {
    let mut model = fresh(true);
    model.handle(Input::Extension(Some(case("covered"))), NOW);
    act(&mut model, Action::PlanLogin(false));
    act(&mut model, Action::TakeLogin);
    act(&mut model, Action::AskRemoveExtension);
    act(&mut model, Action::Dismiss);
    assert_eq!(*model.page(), Page::Setup(Step::Extension));
    act(&mut model, Action::AskRemoveExtension);
    act(&mut model, Action::RemoveExtension);
    model.handle(Input::Extension(Some(case("login"))), NOW);
    model.handle(Input::ExtensionRemoved(Ok(())), NOW);
    assert_eq!(*model.page(), Page::Setup(Step::Extension));
    assert_eq!(troubles(&model), [Trouble::ExtensionLogin]);
}

#[test]
fn only_gnome_is_asked_about_the_extension() {
    for needs in [true, false] {
        let mut model = fresh(needs);
        let effects = [
            model.handle(Input::Changed(Topic::Clipboard), NOW),
            act(&mut model, Action::Check),
            model.handle(
                Input::Connected {
                    events: 0,
                    seen: Seen::default(),
                },
                NOW,
            ),
        ];
        for effects in effects {
            let program = Effect::Ask(Purpose::Program, Request::Diagnose);
            assert!(effects.contains(&program));
            assert_eq!(effects.contains(&Effect::LookAtExtension), needs);
        }
    }
}

/// The page cannot say what is to be removed, turned on or ended, and neither can the model.
#[test]
fn invariant_s22_nothing_about_the_extension_can_be_chosen() {
    for action in EVERYTHING {
        let sent = serde_json::to_value(&action).unwrap();
        // A variant with anything in it would be an object.
        assert!(sent.is_string(), "{sent}");
    }
    let mut named = serde_json::Map::new();
    named.insert("RemoveExtension".to_owned(), "/home/someone".into());
    let named: Result<Action, _> = serde_json::from_value(named.into());
    named.unwrap_err();
    for effect in [
        Effect::LookAtExtension,
        Effect::RemoveExtension,
        Effect::EnableExtension,
        Effect::LogOut,
    ] {
        assert!(!format!("{effect:?}").contains(['(', '{', '"']));
    }
}
