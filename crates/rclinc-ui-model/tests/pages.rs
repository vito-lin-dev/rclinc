//! What each page says, in both languages.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_client::{Response, StatusReport};
use rclinc_core::{DeviceId, DeviceName};
use rclinc_ui_model::{
    Action, Block, Button, Fields, Icon, Input, Item, Language, Model, Mood, Platform, Purpose,
    Step, Text, Trouble, View, blocked,
    samples::{NOW, Samples, device, picture},
};
use serde_json::Value;

const BOTH: [Language; 2] = [Language::English, Language::Chinese];

fn samples(language: Language) -> Samples {
    Samples {
        language,
        platform: Platform::Mac,
        name: DeviceName::new("laptop").unwrap(),
        texts: vec!["first copy\nsecond line".to_owned(), "x".to_owned()],
        reason: "daemon says: peer revoked".to_owned(),
    }
}

/// All strings the page gets as text, but not the actions.
fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(values) => values.iter().for_each(|value| strings(value, found)),
        Value::Object(fields) => {
            let is_text = |name: &str| !["action", "submit", "change"].contains(&name);
            let texts = fields.iter().filter(|(name, _)| is_text(name));
            texts.for_each(|(_, value)| strings(value, found));
        }
        _ => {}
    }
}

fn texts(view: &View) -> Vec<String> {
    let mut found = Vec::new();
    strings(&serde_json::to_value(&view.blocks).unwrap(), &mut found);
    strings(&serde_json::to_value(&view.tabs).unwrap(), &mut found);
    found
}

/// The sample with this name in both languages.
fn both(name: &str) -> [(Language, View); 2] {
    BOTH.map(|language| {
        let all = samples(language).all();
        let found = all.into_iter().find(|(known, _)| known == name);
        (language, found.unwrap().1.view(NOW))
    })
}

/// Checks that `view` has a text, whatever it is filled with.
fn has(view: &View, language: Language, text: Text) -> bool {
    let pattern = language.text(text);
    let parts: Vec<_> = pattern
        .split('{')
        .map(|part| part.split_once('}').map_or(part, |(_, rest)| rest))
        .collect();
    texts(view).iter().any(|text| {
        let mut rest = text.as_str();
        parts.iter().all(|part| match rest.split_once(part) {
            Some((_, after)) => {
                rest = after;
                true
            }
            None => false,
        })
    })
}

fn has_trouble(view: &View, language: Language, trouble: Trouble) -> bool {
    let expected = language.trouble(trouble);
    view.blocks.iter().any(|block| match block {
        Block::Problem { what, why, fix, .. } => {
            [what.as_str(), why.as_str(), fix.as_str()] == expected
        }
        _ => false,
    })
}

fn buttons(view: &View) -> Vec<Button> {
    let mut found = Vec::new();
    for block in &view.blocks {
        match block {
            Block::Problem { buttons, .. }
            | Block::Notice { buttons, .. }
            | Block::Buttons { buttons } => {
                found.extend(buttons.clone());
            }
            Block::Choice { options, .. } => found.extend(options.clone()),
            Block::List { items, .. } => {
                for item in items {
                    found.extend(item.open.clone());
                    found.extend(item.buttons.clone());
                }
            }
            _ => {}
        }
    }
    found
}

#[test]
fn every_state_says_what_it_should() {
    use Text::*;
    for (name, expected) in [
        ("starting", vec![StateStarting]),
        ("service lost", vec![StateReconnecting]),
        (
            "one online",
            vec![StateOne, PauseFive, RecentTitle, RecentHint],
        ),
        ("two online", vec![StateMany]),
        ("nobody online", vec![StateNobody, StateNobodyHint]),
        ("alone", vec![StateAlone, StateAloneHint, AddTitle]),
        ("joining", vec![StateJoining, StateJoiningHint]),
        ("paused", vec![StatePaused, StatePausedHint, Resume]),
        ("paused 12 minutes", vec![StatePausedFor, Resume]),
        ("only sends", vec![StateOnlySends]),
        ("only receives", vec![StateOnlyReceives]),
        ("one not shared", vec![NotSharedOne]),
        ("several not shared", vec![NotSharedMany]),
        ("nothing copied", vec![RecentEmpty]),
        ("nothing found", vec![RecentNoMatch]),
        ("copied", vec![EntryCopied]),
        ("hidden", vec![EntryHidden, EntryShow]),
        (
            "images",
            vec![EntryImage, EntryArriving, EntryElsewhere, EntryNowhere],
        ),
        ("images hidden", vec![EntryImage, EntryShow, EntryNowhere]),
        ("image coming", vec![EntryComing]),
        (
            "devices with and without images",
            vec![DeviceNoImages, Download, DeviceImagesOff, DeviceVersion],
        ),
        (
            "setup Welcome",
            vec![
                WelcomeTitle,
                WelcomeWhat,
                WelcomePrivacy,
                WelcomeUpdates,
                QuestionsMac,
            ],
        ),
        ("setup Name", vec![NameTitle, NameLabel, NameHint]),
        (
            "setup Kind",
            vec![KindTitle, KindFirst, KindJoin, KindLater],
        ),
        ("setup founding", vec![Working]),
        ("setup Join", vec![JoinTitle, JoinHow, CodeLabel, JoinOther]),
        ("setup other network", vec![JoinOtherHow, IdLabel]),
        ("setup joining", vec![JoinRunning]),
        ("setup Login", vec![LoginTitle, LoginWhat, LoginSwitch]),
        ("setup login working", vec![Working]),
        ("setup Done", vec![DoneTitle, DoneMac, DoneStart]),
        (
            "adding code",
            vec![
                AddHow,
                AddExpires,
                AddSetUp,
                AddOther,
                AddOtherHow,
                AddLater,
            ],
        ),
        ("adding done", vec![AddDone, AddAnother, AddFinish]),
        (
            "Devices",
            vec![
                ThisComputer,
                DeviceNear,
                DeviceFar,
                DeviceRelay,
                DeviceDirect,
                DeviceOnline,
                DeviceOffline,
                DeviceAddedByRemoved,
                DeviceFirst,
                DeviceRemove,
                AddTitle,
                MoveStart,
            ],
        ),
        (
            "removing",
            vec![RemoveTitle, RemoveWhat, RemoveFinal, Cancel],
        ),
        ("removed device", vec![RemoveDone]),
        (
            "clearing",
            vec![
                ClearTitle, ClearWhat, ClearLater, ClearNot, ClearFinal, Cancel, ClearAll,
            ],
        ),
        ("cleared", vec![ClearDone, RecentEmpty]),
        (
            "welcome from an image",
            vec![ImageTitle, ImageHow, ImageWhy, WelcomeTitle, WelcomeBegin],
        ),
        (
            "recent from an image",
            vec![ImageTitle, ImageHow, ImageWhy, PauseLabel],
        ),
        (
            "Check",
            vec![
                CheckTitle,
                EventAdded,
                EventAddedByRemoved,
                EventRemoved,
                EventThisAdded,
                EventThisRemoved,
                EventStranger,
                EventWrongCode,
                EventPairingFailed,
                EventJoinFailed,
                EventWrongDevice,
                EventOtherVersion,
                EventNewerVersion,
                EventMisbehaved,
                EventExhausted,
                EventLargeImage,
                EventNoImage,
                AgoNow,
                AgoMinutes,
                AgoHours,
                AgoDays,
            ],
        ),
        (
            "devices of other versions",
            vec![
                DeviceOffline,
                DeviceOtherVersion,
                DeviceOtherProgram,
                Download,
            ],
        ),
        (
            "checked other versions",
            vec![CheckOne, CheckDeviceVersion, Download],
        ),
        ("no events", vec![EventsEmpty]),
        ("checking", vec![CheckRunning]),
        (
            "checked ok",
            vec![
                CheckFine,
                CheckOwnCopy,
                CheckReport,
                CheckKeyGood,
                CheckLookupGood,
            ],
        ),
        ("lookup off", vec![CheckLookupOff]),
        ("lookup not known", vec![CheckLookupUnknown]),
        (
            "checked warn",
            vec![CheckMany, CheckFirewallBad, CheckOtherBad],
        ),
        (
            "checked fail",
            vec![CheckMany, CheckKeyBad, CheckServiceManual],
        ),
        ("checked other copy", vec![CheckOne, CheckOtherCopy]),
        (
            "replacing",
            vec![
                ReplaceTitle,
                ReplaceWhat,
                ReplaceKeeps,
                ReplaceOther,
                ReplaceWhere,
                WelcomeQuestions,
                QuestionsMac,
                Cancel,
                FixReplace,
            ],
        ),
        ("replacing working", vec![ReplaceTitle, Working]),
        ("replaced", vec![ReplaceDone]),
        (
            "removing extension",
            vec![
                RemoveExtensionTitle,
                RemoveExtensionWhat,
                RemoveExtensionKeeps,
                RemoveExtensionThen,
                Cancel,
                FixRemoveExtension,
            ],
        ),
        (
            "removing extension working",
            vec![RemoveExtensionTitle, Working],
        ),
        ("extension removed", vec![RemoveExtensionDone, FixLogOut]),
        (
            "allowing extensions",
            vec![AllowExtensionsTitle, AllowExtensionsWhat, Cancel, FixTurnOn],
        ),
        ("extension turned on", vec![ExtensionTurnedOn]),
        (
            "logging out",
            vec![LogOutTitle, LogOutWhat, LogOutThen, Cancel, FixLogOut],
        ),
        (
            "setup extension covered",
            vec![ExtensionTitle, ExtensionWhat, FixRemoveExtension, AddLater],
        ),
        ("setup extension off", vec![ExtensionTitle, FixTurnOn]),
        ("setup extension login", vec![ExtensionTitle, FixLogOut]),
        ("extension unnoticed", vec![CheckClipboardBad, FixRestart]),
        ("copy missing", vec![TryAgain, FixReplace]),
        ("settings with own copy", vec![LoginSwitch]),
        (
            "settings with another copy",
            vec![SettingsLoginOther, FixReplace],
        ),
        (
            "settings with another copy, from an image",
            vec![SettingsLoginOther, SettingsLoginPlace],
        ),
        ("settings with a copy started by hand", vec![LoginSwitch]),
        (
            "version of own copy",
            vec![CheckVersionBad, FixRestart, CheckOwnCopy],
        ),
        (
            "version of another copy",
            vec![CheckVersionCopy, FixReplace, CheckOtherCopy],
        ),
        (
            "version of another copy, from an image",
            vec![CheckVersionCopy, SettingsLoginPlace],
        ),
        (
            "version of a copy started by hand",
            vec![CheckVersionManual],
        ),
        (
            "Settings",
            vec![
                SettingsLanguage,
                LoginSwitch,
                SettingsHide,
                SettingsUpdates,
                SettingsUpdatesHint,
                SettingsNotify,
                SettingsImages,
                SettingsImagesHint,
                SettingsDirection,
                SettingsLocal,
                SettingsRestart,
                StartOver,
                SettingsVersion,
                UpdateUnknown,
                UpdateCheck,
            ],
        ),
        ("looking for an update", vec![UpdateSearching]),
        (
            "settings with the newest version",
            vec![SettingsVersion, UpdateNone, AgoNow, UpdateCheck],
        ),
        (
            "settings with the newer version",
            vec![SettingsVersion, UpdateNew, UpdateCheck, Download],
        ),
        (
            "recent with the newer version",
            vec![UpdateNew, UpdateHow, UpdateSkip, Download, RecentTitle],
        ),
        ("looking again too soon", vec![UpdateTooSoon, UpdateCheck]),
        (
            "settings for the local network",
            vec![SettingsUpdates, SettingsUpdatesLocal, UpdateCheck],
        ),
        (
            "starting over",
            vec![StartOverTitle, StartOverWhat, StartOverOld, StartOverFinal],
        ),
        ("removed", vec![MoveStart, StartOver]),
        ("devices after removal", vec![MoveStart]),
        (
            "moving",
            vec![
                MoveTitle,
                MoveWhat,
                MoveOthers,
                StartOverOld,
                MoveHint,
                MoveHow,
                CodeLabel,
                JoinOther,
                Cancel,
                MoveConfirm,
            ],
        ),
        (
            "moving alone",
            vec![MoveTitle, MoveWhat, MoveHow, Cancel, MoveConfirm],
        ),
        (
            "moving after removal",
            vec![MoveTitle, MoveRemoved, MoveHow, Cancel, MoveConfirm],
        ),
        ("moving other network", vec![JoinOtherHow, IdLabel]),
        ("moving leaving", vec![MoveTitle, MoveRunning]),
        ("moving joining", vec![MoveTitle, JoinRunning]),
        (
            "moving failed WrongCode",
            vec![
                MoveTitle, MoveLeft, MoveHow, CodeLabel, MoveFirst, JoinStart,
            ],
        ),
        ("moved", vec![MoveDone, DevicesTitle, DeviceNear]),
        (
            "moved, but the other is off",
            vec![DevicesTitle, StateJoining, StateJoiningHint],
        ),
        ("closing", vec![NoticeClosed, NoticeClosedBody]),
        ("quitting", vec![QuitTitle, QuitService]),
        ("quitting own", vec![QuitTitle, QuitOwn]),
    ] {
        for (language, view) in both(name) {
            for text in &expected {
                assert!(has(&view, language, *text), "{name}: {text:?} {view:#?}");
            }
        }
    }
}

#[test]
fn every_problem_is_told_in_three_sentences_and_offers_help() {
    use Trouble::*;
    for (name, trouble) in [
        ("service older", ServiceOlder),
        ("service older copy", ServiceOlderCopy),
        ("service older place", ServiceOlderPlace),
        ("service older manual", ServiceOlderManual),
        ("not replaced", ReplaceFailed),
        ("service newer", ServiceNewer),
        ("service not started", ServiceFailed),
        ("service stopped", ServiceStopped),
        ("service foreign", ServiceForeign),
        ("settings unreadable", SettingsUnreadable),
        ("settings not saved", SettingsNotSaved),
        ("removed", Removed),
        ("exhausted", Exhausted),
        ("clipboard", Clipboard),
        ("copy gone", EntryGone),
        ("image gone", ImageGone),
        ("old extension", OldExtension),
        ("extension login", ExtensionLogin),
        ("extension covered", ExtensionCovered),
        ("extension kept", ExtensionKept),
        ("extension off", ExtensionOff),
        ("extension all off", ExtensionOff),
        ("extension missing", ExtensionMissing),
        ("extension outdated", ExtensionMissing),
        ("extension failing", ExtensionFails),
        ("extension not removed", ExtensionNotRemoved),
        ("extension not turned on", ExtensionNotTurnedOn),
        ("logout failed", LogoutFailed),
        ("no browser", NoBrowser),
        ("update Offline", UpdateOffline),
        ("update TooSlow", UpdateSlow),
        ("update TooMany", UpdateLimit),
        ("update NoRelease", UpdateNone),
        ("update Strange", UpdateStrange),
        ("not removed", RequestFailed),
        ("not cleared", RequestFailed),
        ("check failed", CheckFailed),
        ("not started over", StartOverFailed),
        ("adding refused", RequestFailed),
        ("adding failed", AddFailed),
        ("adding expired", CodeExpired),
        ("setup bad name", NameInvalid),
        ("setup bad code", CodeInvalid),
        ("setup bad id", IdInvalid),
        ("setup LoginFailed", LoginFailed),
        ("setup WrongPlace", WrongPlace),
        ("setup failed NobodyFound", NobodyFound),
        ("setup failed NobodyReachable", NobodyReachable),
        ("setup failed NobodyOpen", NobodyOpen),
        ("setup failed NoDiscovery", SearchOff),
        ("setup failed Unreachable", Unreachable),
        ("setup failed WrongDevice", WrongDevice),
        ("setup failed NotOpen", NobodyOpen),
        ("setup failed WrongCode", WrongCode),
        ("setup failed Interrupted", Interrupted),
        ("setup failed Refused", Refused),
        ("setup failed NotPossible", JoinImpossible),
        ("moving bad code", CodeInvalid),
        ("moving bad id", IdInvalid),
        ("moving not started over", StartOverFailed),
        ("moving failed NobodyFound", NobodyFound),
        ("moving failed NobodyReachable", NobodyReachable),
        ("moving failed NobodyOpen", NobodyOpen),
        ("moving failed NoDiscovery", SearchOff),
        ("moving failed WrongDevice", WrongDevice),
        ("moving failed WrongCode", WrongCode),
        ("moving failed Interrupted", Interrupted),
        ("moving failed Refused", Refused),
        ("moving failed NotPossible", JoinImpossible),
    ] {
        for (language, view) in both(name) {
            assert!(has_trouble(&view, language, trouble), "{name}: {view:#?}");
            for block in &view.blocks {
                if let Block::Problem { buttons, .. } = block {
                    assert!(!buttons.is_empty(), "{name}");
                }
            }
        }
    }
}

#[test]
fn a_new_version_is_only_announced_as_long_as_it_matters() {
    for name in [
        "one online",
        "recent with the newest version",
        "recent without the newest version",
        "recent without the newer version",
    ] {
        for (language, view) in both(name) {
            for text in [Text::UpdateNew, Text::UpdateSkip, Text::Download] {
                assert!(!has(&view, language, text), "{name}: {text:?}");
            }
        }
    }
    for (_, view) in both("recent with the newer version") {
        // Above everything else.
        assert!(matches!(view.blocks[0], Block::Notice { .. }));
    }
}

/// It is in the way of nothing.
#[test]
fn the_note_about_disk_images_is_above_everything_else() {
    for (with, without) in [
        ("welcome from an image", "setup Welcome"),
        ("recent from an image", "one online"),
    ] {
        for ((_, with), (language, without)) in both(with).into_iter().zip(both(without)) {
            assert!(matches!(
                &with.blocks[0],
                Block::Notice { buttons, .. } if buttons.is_empty()
            ));
            assert!(!has(&without, language, Text::ImageTitle));
            if without.page == "SetupWelcome" {
                assert_eq!(with.blocks[1..], without.blocks);
            }
        }
    }
}

#[test]
fn whoever_cannot_start_says_why() {
    for language in BOTH {
        let view = blocked(language);
        assert!(has_trouble(&view, language, Trouble::StillOpen));
        let actions: Vec<_> = buttons(&view).into_iter().map(|it| it.action).collect();
        assert_eq!(actions, [Action::Quit]);
    }
}

#[test]
fn the_switch_for_updates_is_fixed_in_the_local_network() {
    let switch = |view: &View| {
        let action = Action::SetCheckUpdates(false);
        let mut blocks = view.blocks.iter();
        blocks.find_map(|block| match block {
            Block::Switch {
                on,
                fixed,
                action: given,
                ..
            } if *given == action => Some((*on, *fixed)),
            _ => None,
        })
    };
    for (_, view) in both("Settings") {
        assert_eq!(switch(&view), Some((true, false)));
    }
    for (_, view) in both("settings for the local network") {
        assert_eq!(switch(&view), Some((false, true)));
    }
}

/// It is only a guess for an address that somebody has typed.
#[test]
fn only_what_is_known_is_said_about_another_version() {
    for (language, view) in both("devices of other versions") {
        let said = language.text(Text::DeviceOtherProgram);
        let lines = texts(&view);
        assert_eq!(lines.iter().filter(|line| *line == said).count(), 1);
        let version = language.text(Text::DeviceOtherVersion);
        assert_eq!(lines.iter().filter(|line| *line == version).count(), 3);
    }
    for (language, view) in both("Devices") {
        for text in [Text::DeviceOtherVersion, Text::Download] {
            assert!(!has(&view, language, text), "{text:?}");
        }
    }
    for (language, view) in both("checked fail") {
        assert!(has(&view, language, Text::CheckDeviceBad));
        assert!(!has(&view, language, Text::Download));
    }
}

/// Only those that would lose this computer are named, and only what helps is said.
#[test]
fn moving_tells_what_happens_to_this_computer() {
    for (name, others, silent) in [
        ("moving", 6, vec![Text::MoveRemoved]),
        (
            "moving alone",
            0,
            vec![
                Text::MoveRemoved,
                Text::MoveOthers,
                Text::StartOverOld,
                Text::MoveHint,
            ],
        ),
        (
            "moving after removal",
            0,
            vec![
                Text::MoveWhat,
                Text::MoveOthers,
                Text::StartOverOld,
                Text::MoveHint,
            ],
        ),
    ] {
        for (language, view) in both(name) {
            let lists = view.blocks.iter().filter_map(|block| match block {
                Block::List { items, .. } => Some(items),
                _ => None,
            });
            let named: Vec<_> = lists.flatten().map(|item| item.title.as_str()).collect();
            assert_eq!(named.len(), others, "{name}");
            for (number, shown) in (2..).zip(named) {
                assert_eq!(shown, format!("laptop ({})", device(number).short()));
            }
            for text in silent.iter().chain(&[Text::MoveLeft]) {
                assert!(!has(&view, language, *text), "{name}: {text:?}");
            }
        }
    }
}

/// Whoever fails after the old identity is gone must not think that nothing has changed.
#[test]
fn a_failure_after_leaving_says_that_the_devices_have_been_left() {
    let mut count = 0;
    for language in BOTH {
        for (name, model) in samples(language).all() {
            let view = model.view(NOW);
            let is_late = name.starts_with("moving failed");
            assert_eq!(has(&view, language, Text::MoveLeft), is_late, "{name}");
            count += usize::from(is_late);
        }
    }
    assert_eq!(count, 18);
}

/// "Turned off" and "works" are not the same.
#[test]
fn only_one_answer_tells_whether_other_networks_find_this_computer() {
    let all = [
        Text::CheckLookupGood,
        Text::CheckLookupOff,
        Text::CheckLookupUnknown,
        Text::CheckLookupBad,
    ];
    for (name, expected) in [
        ("checked ok", Text::CheckLookupGood),
        ("lookup off", Text::CheckLookupOff),
        ("lookup not known", Text::CheckLookupUnknown),
        ("checked warn", Text::CheckLookupBad),
    ] {
        for (language, view) in both(name) {
            let shown = all.into_iter().filter(|text| has(&view, language, *text));
            assert_eq!(shown.collect::<Vec<_>>(), [expected], "{name}");
        }
    }
}

/// The background service of this app can only take the place of another copy that starts at
/// login, and only if this app will still be there.
#[test]
fn only_another_copy_can_be_replaced_and_only_from_a_lasting_place() {
    let expected = [
        "copy missing",
        "service older copy",
        "settings with another copy",
        "version of another copy",
    ];
    for language in BOTH {
        let mut offered = Vec::new();
        for (name, model) in samples(language).all() {
            let buttons = buttons(&model.view(NOW));
            if buttons.iter().any(|it| it.action == Action::AskReplace) {
                offered.push(name);
            }
        }
        offered.sort();
        assert_eq!(offered, expected);
    }
}

/// Whether the page has the extension or the clipboard in its list, and what is there.
fn entries_about_the_clipboard(view: &View, language: Language) -> Vec<Item> {
    let troubles = [
        Trouble::ExtensionLogin,
        Trouble::ExtensionCovered,
        Trouble::ExtensionOff,
        Trouble::ExtensionMissing,
        Trouble::ExtensionFails,
    ];
    let texts = [
        Text::CheckClipboardGood,
        Text::CheckClipboardBad,
        Text::CheckExtensionGood,
        Text::CheckExtensionBad,
    ];
    let titles: Vec<_> = troubles
        .iter()
        .map(|trouble| language.trouble(*trouble)[0])
        .chain(texts.iter().map(|text| language.text(*text)))
        .collect();
    let lists = view.blocks.iter().filter_map(|block| match block {
        Block::List { items, .. } => Some(items.clone()),
        _ => None,
    });
    let mut items: Vec<_> = lists.flatten().collect();
    items.retain(|item| titles.contains(&item.title.as_str()));
    items
}

/// One cause is one entry, and what helps is there.
#[test]
fn the_check_names_the_extension_once_and_offers_help() {
    use Action::*;
    for (name, action) in [
        ("login", AskLogOut),
        ("covered", AskRemoveExtension),
        ("kept", Check),
        ("off", EnableExtension),
        ("all off", EnableExtension),
        ("missing", Download),
        ("outdated", Download),
        ("failing", Check),
    ] {
        for (language, view) in both(&format!("checked extension {name}")) {
            let items = entries_about_the_clipboard(&view, language);
            assert_eq!(items.len(), 1, "{name}: {items:?}");
            let item = &items[0];
            assert_eq!(item.mood, Some(Mood::Bad));
            assert_eq!(item.lines.len(), 2, "{name}: {item:?}");
            let actions: Vec<_> = item.buttons.iter().map(|it| &it.action).collect();
            assert_eq!(actions, [&action], "{name}");
            // What `rclinc doctor` says about both is still there for those who know more.
            assert!(item.details.as_ref().unwrap().lines.len() >= 4, "{item:?}");
        }
    }
}

/// So that no new page or problem is forgotten in the samples.
#[test]
fn every_trouble_is_shown_somewhere() {
    const ONLY_PHONES: [Trouble; 12] = [
        Trouble::NotificationsOpen,
        Trouble::NotificationsRefused,
        Trouble::KeyLost,
        Trouble::LocalNetworkOpen,
        Trouble::LocalNetworkRefused,
        Trouble::CameraOpen,
        Trouble::CameraRefused,
        Trouble::CameraFailed,
        Trouble::ScanForeign,
        Trouble::ScanNewer,
        Trouble::ScanDamaged,
        Trouble::ScanOwn,
    ];
    let views = |platform| {
        let samples = Samples {
            platform,
            ..samples(Language::English)
        };
        let samples = samples.all().into_iter();
        samples.map(|(_, model)| model.view(NOW))
    };
    let on_phones: Vec<_> = views(Platform::Android).collect();
    let views: Vec<_> = views(Platform::Mac)
        .chain([blocked(Language::English)])
        .collect();
    for trouble in Trouble::ALL {
        let mut views = match ONLY_PHONES.contains(trouble) {
            true => on_phones.iter(),
            false => views.iter(),
        };
        assert!(
            views.any(|view| has_trouble(view, Language::English, *trouble)),
            "{trouble:?}"
        );
    }
}

#[test]
fn every_page_is_complete_in_both_languages() {
    let [english, chinese] = BOTH.map(|language| samples(language).all());
    for ((name, english), (_, chinese)) in english.iter().zip(&chinese) {
        let views = [english.view(NOW), chinese.view(NOW)];
        let [english, chinese] = views.map(|view| {
            let texts = texts(&view);
            for text in &texts {
                assert!(!text.contains(['{', '}']), "{name}: {text}");
            }
            (texts, view.page, view.language)
        });
        assert_eq!(english.0.len(), chinese.0.len(), "{name}");
        assert_eq!(english.1, chinese.1);
        assert_eq!((english.2, chinese.2), ("en", "zh-Hant"));
        assert_ne!(english.0, chinese.0, "{name}");
    }
}

/// Words of the program may only appear in what is shown on request, and there they come
/// from the background service.
#[test]
fn words_of_the_program_stay_in_the_details() {
    for language in BOTH {
        for (name, model) in samples(language).all() {
            let mut value = serde_json::to_value(model.view(NOW).blocks).unwrap();
            hide_details(&mut value);
            let mut found = Vec::new();
            strings(&value, &mut found);
            for text in found {
                assert!(!text.contains("revoked"), "{name}: {text}");
                for number in 1..10 {
                    let id = device(number).to_string();
                    assert!(!text.contains(&id), "{name}: {text}");
                }
            }
        }
    }
}

fn hide_details(value: &mut Value) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(hide_details),
        Value::Object(fields) => {
            fields.remove("details");
            if fields.get("kind").is_some_and(|kind| kind == "report") {
                fields.clear();
            }
            fields.values_mut().for_each(hide_details);
        }
        _ => {}
    }
}

const ATTACK: &str = "\x1b[2J\x1b]0;t\x07\u{9b}6n\r\x08\x7f\u{202e}\u{2066}";

#[test]
fn invariant_s19_nothing_shown_has_control_characters() {
    for language in BOTH {
        let samples = Samples {
            // A name with control characters is no name, but it may turn the text around.
            name: DeviceName::new("evil\u{202e}\u{2066}").unwrap(),
            texts: vec![ATTACK.to_owned(), format!("a{ATTACK}\n{ATTACK}")],
            reason: format!("line\n{ATTACK}"),
            ..samples(language)
        };
        for (name, model) in samples.all() {
            let view = model.view(NOW);
            let is_report = |text: &String| text.starts_with("first line\n");
            for text in texts(&view) {
                let text = match is_report(&text) {
                    true => text.replace('\n', ""),
                    false => text,
                };
                let is_bad = |c: char| {
                    c.is_control()
                        || ('\u{202a}'..='\u{202e}').contains(&c)
                        || ('\u{2066}'..='\u{2069}').contains(&c)
                };
                assert!(!text.contains(is_bad), "{name}: {text:?}");
            }
            for item in model.tray(NOW).items {
                assert!(!item.label.as_str().contains(char::is_control));
            }
        }
    }
}

#[test]
fn hidden_copies_only_show_where_they_come_from() {
    for language in BOTH {
        let samples = Samples {
            texts: vec!["a secret text".to_owned(), "another secret".to_owned()],
            ..samples(language)
        };
        let mut model = samples.hidden();
        let shown = serde_json::to_string(&model.view(NOW)).unwrap();
        assert!(!shown.contains("secret"), "{shown}");
        assert!(shown.contains("laptop") && shown.contains("13"));

        // Not even if somebody searches for it.
        let search = Fields::from([("search".to_owned(), "secret".to_owned())]);
        model.handle(Input::Act(Action::Search, search), NOW);
        assert!(has(&model.view(NOW), language, Text::RecentNoMatch));
        model.handle(Input::Act(Action::Search, Fields::new()), NOW);

        // Only the one the user asks for.
        let hash = samples.copies(false)[0].hash.clone();
        let reveal = Input::Act(Action::Reveal(hash.clone()), Fields::new());
        model.handle(reveal, NOW);
        let answer = Response::History(samples.copies(true));
        model.handle(Input::Answered(Purpose::Reveal(hash), Ok(answer)), NOW);
        let shown = serde_json::to_string(&model.view(NOW)).unwrap();
        assert!(shown.contains("a secret text") && !shown.contains("another secret"));

        // And not for ever.
        model.handle(Input::Closed, NOW);
        model.handle(Input::Act(Action::Dismiss, Fields::new()), NOW);
        let shown = serde_json::to_string(&model.view(NOW)).unwrap();
        assert!(!shown.contains("secret"), "{shown}");
    }
}

/// The entries of the only list on the page.
fn items(view: &View) -> &[Item] {
    let mut lists = view.blocks.iter().filter_map(|block| match block {
        Block::List { items, .. } => Some(items),
        _ => None,
    });
    let items = lists.next().unwrap();
    assert_eq!(lists.count(), 0);
    items
}

#[test]
fn an_image_shows_what_it_looks_like_and_where_it_is() {
    let [(_, view), (_, chinese)] = both("images");
    let texts = |item: &Item| {
        let lines = item.lines.iter().map(|line| line.as_str().to_owned());
        let title = [item.title.as_str().to_owned()].into_iter();
        title.chain(lines).collect::<Vec<_>>()
    };
    let detail = |view: &View, number: usize| texts(&items(view)[number])[1].clone();
    assert_eq!(texts(&items(&view)[0])[0], "Image, 1920 × 1080");
    assert!(detail(&view, 0).ends_with(", 5 KB"));
    assert!(detail(&view, 1).ends_with(", 1.3 MB"));
    assert!(detail(&view, 2).ends_with(", 16.0 MB"));
    let states: Vec<_> = items(&view)[..4]
        .iter()
        .map(|item| texts(item).get(2).cloned())
        .collect();
    let expected = [
        None,
        Some("On its way: 45%"),
        Some("Click to get it"),
        Some("This image is no longer available"),
    ];
    assert_eq!(states, expected.map(|text| text.map(str::to_owned)));
    let states = items(&chinese)[..4]
        .iter()
        .map(|item| texts(item).get(2).cloned());
    let states: Vec<_> = states.flatten().collect();
    assert_eq!(
        states,
        ["正在取得：45%", "按一下以取得", "這張圖片已經無法取得"]
    );

    // The picture is only there where there is one, and the last image cannot be copied.
    for item in items(&view) {
        let is_first = item.title.as_str() == "Image, 1920 × 1080";
        let shown = item.picture.as_ref();
        assert_eq!(
            shown.map(|shown| &shown.data),
            is_first.then(picture).as_ref()
        );
        let is_gone = item.title.as_str() == "Image, 1920 × 1083";
        assert_eq!(item.open.is_none(), is_gone, "{item:#?}");
    }
    let name = items(&view)[2]
        .open
        .as_ref()
        .unwrap()
        .name
        .as_ref()
        .unwrap();
    assert!(
        name.as_str()
            .starts_with("Copy again: Image, 1920 × 1082, ")
    );
    assert!(name.as_str().ends_with(", 16.0 MB, Click to get it"));
}

#[test]
fn a_hidden_image_has_no_picture_until_it_is_asked_for() {
    for (_, view) in both("images hidden") {
        assert!(items(&view).iter().all(|item| item.picture.is_none()));
        let asking = items(&view).iter().map(|item| item.buttons.len());
        assert_eq!(asking.collect::<Vec<_>>(), [1, 0, 0, 0]);
    }
    for (_, view) in both("images revealed") {
        let first = &items(&view)[0];
        assert!(first.picture.is_some() && first.buttons.is_empty());
    }
}

/// The page only gets the name. Everything else is a command that needs one.
#[test]
fn invariant_s29_the_bytes_of_a_picture_are_not_part_of_the_page() {
    let [(_, view), _] = both("images");
    let id = &items(&view)[0].picture.as_ref().unwrap().id;
    let page = serde_json::to_value(&view).unwrap();
    let list = page["blocks"].as_array().unwrap().iter();
    let list: Vec<_> = list.filter(|block| block["kind"] == "list").collect();
    assert_eq!(
        list[0]["items"][0]["picture"],
        serde_json::json!({ "id": id })
    );
    assert_eq!(view.picture(id), Some(&picture()));
    assert_eq!(view.picture("0123456789abcdef"), None);
    assert!(!format!("{view:?}").contains("137, 80, 78, 71"));
}

#[test]
fn an_image_that_is_too_large_is_explained() {
    for (language, text) in [
        (
            Language::English,
            "The image is too large. It stays on this computer.",
        ),
        (Language::Chinese, "圖片太大，沒有同步。"),
    ] {
        let views = both("Check").into_iter();
        let view = views
            .filter(|(other, _)| *other == language)
            .map(|(_, view)| view);
        let texts: Vec<_> = view.flat_map(|view| texts(&view)).collect();
        assert!(texts.iter().any(|shown| shown == text), "{texts:#?}");
    }
}

#[test]
fn only_devices_that_get_no_images_are_explained() {
    let [(_, view), _] = both("devices with and without images");
    let has = |number: usize, text| {
        let lines = &items(&view)[number].lines;
        lines
            .iter()
            .any(|line| line.as_str() == Language::English.text(text))
    };
    assert!(has(1, Text::DeviceNoImages) && !has(1, Text::DeviceImagesOff));
    assert!(!has(2, Text::DeviceNoImages) && has(2, Text::DeviceImagesOff));
    for number in [0, 3, 4] {
        assert!(!has(number, Text::DeviceNoImages) && !has(number, Text::DeviceImagesOff));
    }
    let details = items(&view)[3].details.as_ref().unwrap();
    assert_eq!(details.lines[0].as_str(), "Version: 0.2.0");
}

#[test]
fn previews_are_cut_between_characters() {
    let samples = Samples {
        texts: vec![format!("\n  {}", "你好".repeat(100))],
        ..samples(Language::Chinese)
    };
    let model = samples.connected(samples.status(), Default::default());
    let view = model.view(NOW);
    let title = view.blocks.iter().find_map(|block| match block {
        Block::List { items, .. } => Some(items[0].title.as_str().to_owned()),
        _ => None,
    });
    // 80 columns: 39 characters of two and the sign.
    let expected = format!("{}你…", "你好".repeat(19));
    assert_eq!(title.unwrap(), expected);
}

#[test]
fn searching_finds_texts_and_devices() {
    let samples = samples(Language::English);
    let mut model = samples.connected(samples.status(), Default::default());
    for (wanted, count) in [("SECOND", 1), ("lap", 2), ("", 2), ("nothing", 0)] {
        let fields = Fields::from([("search".to_owned(), wanted.to_owned())]);
        model.handle(Input::Act(Action::Search, fields), NOW);
        let found = buttons(&model.view(NOW));
        let found = found
            .iter()
            .filter(|button| matches!(button.action, Action::Copy(_)));
        assert_eq!(found.count(), count, "{wanted}");
    }
}

#[test]
fn removing_shows_name_and_id_and_needs_a_second_yes() {
    for (_, view) in both("removing") {
        let expected = format!("laptop ({})", device(2).short());
        assert!(texts(&view).iter().any(|text| text.contains(&expected)));
        let actions: Vec<_> = buttons(&view).into_iter().map(|it| it.action).collect();
        assert_eq!(actions, [Action::Dismiss, Action::Remove(device(2))]);
    }
}

#[test]
fn times_are_never_zero() {
    let samples = samples(Language::English);
    for (left, expected) in [
        (1, "Paused, 1 minute left"),
        (60, "Paused, 1 minute left"),
        (61, "Paused, 2 minutes left"),
        (3_600, "Paused, 1 h 0 min left"),
        (5_400, "Paused, 1 h 30 min left"),
    ] {
        let until = u64::try_from((NOW + Duration::from_secs(left)).as_millis()).ok();
        let status = StatusReport {
            pause: Some(rclinc_core::Pause { until }),
            ..samples.status()
        };
        let model = samples.connected(status, Default::default());
        assert_eq!(model.tray(NOW).items[0].label.as_str(), expected);
    }
}

#[test]
fn the_icon_shows_how_things_are() {
    for language in BOTH {
        for (name, model) in samples(language).all() {
            let expected = match name.as_str() {
                "starting" | "one online" | "two online" | "nobody online" | "alone"
                | "joining" | "service lost" => Icon::Normal,
                "paused" | "paused 12 minutes" => Icon::Paused,
                "service older"
                | "service stopped"
                | "service not started"
                | "removed"
                | "exhausted"
                | "clipboard"
                | "settings unreadable" => Icon::Problem,
                _ => continue,
            };
            assert_eq!(model.tray(NOW).icon, expected, "{name}");
        }
    }
}

#[test]
fn the_menu_offers_what_makes_sense() {
    let offered = |name: &str| {
        BOTH.map(|language| {
            let all = samples(language).all();
            let (_, model) = all.into_iter().find(|(known, _)| known == name).unwrap();
            let items = model.tray(NOW).items;
            assert_eq!(items.len(), 7);
            assert!(items.iter().all(|item| !item.label.as_str().is_empty()));
            let actions = items.into_iter().filter_map(|item| item.action);
            actions.collect::<Vec<_>>()
        })
    };
    let running = [
        Action::Open,
        Action::Pause(Some(5)),
        Action::Pause(Some(60)),
        Action::Pause(None),
        Action::AskQuit,
    ];
    assert_eq!(
        offered("one online"),
        [running.clone(), running].map(Vec::from)
    );
    let paused = [Action::Open, Action::Resume, Action::AskQuit];
    assert_eq!(offered("paused"), [paused.clone(), paused].map(Vec::from));
    let nothing = [Action::Open, Action::AskQuit];
    for name in ["starting", "service lost", "removed", "setup Welcome"] {
        assert_eq!(
            offered(name),
            [nothing.clone(), nothing.clone()].map(Vec::from)
        );
    }
}

#[test]
fn each_system_has_its_own_explanations() {
    for (platform, question, done) in [
        (Platform::Mac, Text::QuestionsMac, Text::DoneMac),
        (Platform::Windows, Text::QuestionsWindows, Text::DoneWindows),
        (Platform::Linux, Text::QuestionsLinux, Text::DoneLinux),
    ] {
        for language in BOTH {
            let samples = Samples {
                platform,
                ..samples(language)
            };
            let mut model = samples.start();
            for (step, text) in [(Step::Welcome, question), (Step::Done, done)] {
                model.handle(Input::Act(Action::Setup(step), Fields::new()), NOW);
                assert!(has(&model.view(NOW), language, text));
            }
        }
    }
}

#[test]
fn the_state_has_a_colour() {
    let mood = |model: &Model| {
        let view = model.view(NOW);
        view.blocks.iter().find_map(|block| match block {
            Block::State { mood, .. } => Some(*mood),
            _ => None,
        })
    };
    for (name, model) in samples(Language::English).all() {
        let expected = match name.as_str() {
            "one online" => Mood::Good,
            "nobody online" => Mood::Quiet,
            "paused" => Mood::Paused,
            "service lost" => Mood::Busy,
            _ => continue,
        };
        assert_eq!(mood(&model), Some(expected), "{name}");
    }
}

#[test]
fn devices_with_the_same_name_can_be_told_apart() {
    let id = |number| DeviceId::short(&device(number));
    for (_, view) in both("Devices") {
        let texts = texts(&view);
        for number in 1..=7 {
            let expected = format!("laptop ({})", id(number));
            assert!(texts.contains(&expected), "{texts:?}");
        }
    }
}
