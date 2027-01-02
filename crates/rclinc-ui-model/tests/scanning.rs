//! Showing a QR code, and joining with one.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{net::SocketAddr, time::Duration};

use rclinc_client::{PairingReport, Request, Response};
use rclinc_core::{DeviceName, Invitation, PAIRING_WINDOW, PairingCode};
use rclinc_ui_model::{
    Action, Block, Effect, Fields, Grant, Input, Language, Model, Page, Permit, Phone, Platform,
    Purpose, Squares, Step, Tab, Trouble,
    samples::{self, NOW, device},
};

fn samples(platform: Platform) -> samples::Samples {
    samples::Samples {
        language: Language::English,
        platform,
        name: DeviceName::new("one").unwrap(),
        texts: vec!["first".to_owned()],
        reason: "reason".to_owned(),
    }
}

fn sample(platform: Platform, name: &str) -> Model {
    let all = samples(platform).all().into_iter();
    let mut found = all.filter(|(known, _)| known == name);
    found.next().unwrap().1
}

fn act(model: &mut Model, action: Action) -> Vec<Effect> {
    model.handle(Input::Act(action, Fields::new()), NOW)
}

fn squares(model: &Model, now: Duration) -> Option<Squares> {
    let blocks = model.view(now).blocks.into_iter();
    let mut found = blocks.filter_map(|block| match block {
        Block::Scan { squares, .. } => Some(squares),
        _ => None,
    });
    found.next()
}

/// Reads it as a camera would: with a margin, and several dots for each square.
fn read(squares: &Squares) -> String {
    const DOTS: usize = 4;
    let side = (squares.size + 8) * DOTS;
    let dark = squares.dark.as_bytes();
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
        let at = |dot: usize| (dot / DOTS).checked_sub(4).filter(|it| *it < squares.size);
        match at(x).zip(at(y)) {
            Some((x, y)) if dark[y * squares.size + x] == b'1' => 0,
            _ => 255,
        }
    });
    let grids = picture.detect_grids();
    assert_eq!(grids.len(), 1);
    grids[0].decode().unwrap().1
}

fn code(number: u32) -> PairingCode {
    PairingCode::try_from(number).unwrap()
}

fn answer(model: &mut Model, purpose: Purpose, response: Response) -> Vec<Effect> {
    model.handle(Input::Answered(purpose, Ok(response)), NOW)
}

const ADDRESS: &str = "192.0.2.7:7420";

fn addresses() -> Response {
    Response::Addresses {
        device: device(1),
        addresses: vec![ADDRESS.parse().unwrap()],
    }
}

#[test]
fn the_qr_code_says_the_same_as_the_page() {
    for platform in [
        Platform::Mac,
        Platform::Windows,
        Platform::Linux,
        Platform::Android,
    ] {
        let model = sample(platform, "adding scan");
        let scanned = read(&squares(&model, NOW).unwrap());
        let invitation: Invitation = scanned.parse().unwrap();
        let page = serde_json::to_string(&model.view(NOW)).unwrap();
        let digits = invitation.code().to_string();
        assert!(page.contains(&format!("{} {}", &digits[..3], &digits[3..])));
        assert!(page.contains(&invitation.device().to_string()));
        let address: SocketAddr = ADDRESS.parse().unwrap();
        assert_eq!(invitation.addresses(), [address]);
    }
}

#[test]
fn the_qr_code_goes_with_its_pairing_code() {
    let mut model = sample(Platform::Linux, "adding scan");
    let first = squares(&model, NOW).unwrap();
    assert!(squares(&model, NOW + PAIRING_WINDOW - Duration::from_secs(1)).is_some());
    assert_eq!(squares(&model, NOW + PAIRING_WINDOW), None, "expired");

    for outcome in [
        PairingReport::Expired,
        PairingReport::Failed("wrong code".to_owned()),
        PairingReport::Paired {
            device: device(2),
            name: DeviceName::new("two").unwrap(),
        },
    ] {
        let mut model = model.clone();
        answer(&mut model, Purpose::CodeState, Response::Pairing(outcome));
        assert_eq!(squares(&model, NOW), None);
    }

    act(&mut model, Action::Add);
    assert_eq!(squares(&model, NOW), None);
    let asked = answer(&mut model, Purpose::Code, Response::PairingCode(code(7)));
    assert_eq!(asked, [Effect::Ask(Purpose::Addresses, Request::Addresses)]);
    // The digits are there at once, and the rest as soon as it can be right.
    assert_eq!(squares(&model, NOW), None);
    answer(&mut model, Purpose::Addresses, addresses());
    let second = squares(&model, NOW).unwrap();
    assert_ne!(first, second);
    let invitation: Invitation = read(&second).parse().unwrap();
    assert_eq!(*invitation.code(), code(7));
    act(&mut model, Action::EndAdding);
    assert_eq!(squares(&model, NOW), None);
}

#[test]
fn without_addresses_the_digits_are_enough() {
    let mut model = sample(Platform::Linux, "adding code");
    let failed = Input::Answered(Purpose::Addresses, Err("no".to_owned()));
    assert_eq!(model.handle(failed, NOW), []);
    let view = serde_json::to_string(&model.view(NOW)).unwrap();
    assert!(view.contains("012 345"));
    assert_eq!(squares(&model, NOW), None);
}

fn invitation() -> Invitation {
    Invitation::new(device(2), code(12_345), &[ADDRESS.parse().unwrap()])
}

/// Where a phone can scan: during the first setup, and to join other devices than before.
fn places() -> [Model; 2] {
    let given = "local network Given";
    [
        sample(Platform::Android, &format!("setup Join, {given}")),
        sample(Platform::Android, &format!("moving, {given}")),
    ]
}

fn scan(model: &mut Model, text: &str) -> Vec<Effect> {
    let effects = act(model, Action::Scan);
    assert!(matches!(&effects[..], [Effect::Scan { .. }]), "{effects:?}");
    model.handle(Input::Scanned(text.to_owned()), NOW)
}

#[test]
fn invariant_s36_nobody_joins_without_agreeing() {
    for mut model in places() {
        let before = model.page().clone();
        assert_eq!(scan(&mut model, &invitation().to_string()), []);
        assert_eq!(*model.page(), Page::Accepting);
        let view = serde_json::to_string(&model.view(NOW)).unwrap();
        assert!(view.contains("012 345"), "{view}");
        assert!(view.contains("somebody else"), "{view}");

        // No means no, also afterwards.
        assert_eq!(act(&mut model, Action::Dismiss), []);
        assert_eq!(*model.page(), before);
        assert_eq!(act(&mut model, Action::Accept), []);
        assert_eq!(*model.page(), before);
    }
}

#[test]
fn whoever_agrees_joins_with_all_that_was_scanned() {
    let [mut setup, mut moving] = places();
    scan(&mut setup, &invitation().to_string());
    let effects = act(&mut setup, Action::Accept);
    let [
        Effect::Ask(
            Purpose::Join,
            Request::Accept {
                invitation: sent,
                name,
            },
        ),
    ] = &effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(*sent, invitation());
    assert!(name.is_some());
    assert_eq!(*setup.page(), Page::Setup(Step::Join));
    answer(&mut setup, Purpose::Join, Response::Paired(device(2)));
    assert_eq!(*setup.page(), Page::Setup(Step::Done));

    // This one first has to leave its devices.
    scan(&mut moving, &invitation().to_string());
    assert_eq!(act(&mut moving, Action::Accept), [Effect::StartOver]);
    assert_eq!(*moving.page(), Page::Moving);
}

#[test]
fn what_is_scanned_only_matters_where_the_user_has_asked_for_it() {
    for name in ["adding scan", "setup Kind"] {
        let mut model = sample(Platform::Android, name);
        let before = model.page().clone();
        assert_eq!(act(&mut model, Action::Scan), []);
        let text = invitation().to_string();
        assert_eq!(model.handle(Input::Scanned(text), NOW), []);
        assert_eq!(*model.page(), before);
    }
    // Two quick looks are only one question.
    let [mut model, _] = places();
    scan(&mut model, &invitation().to_string());
    let other = Invitation::new(device(3), code(1), &[]).to_string();
    model.handle(Input::Scanned(other), NOW);
    let view = serde_json::to_string(&model.view(NOW)).unwrap();
    assert!(view.contains("012 345"), "{view}");
}

#[test]
fn computers_have_no_button_for_scanning() {
    let has_one = |model: &Model| {
        let view = serde_json::to_string(&model.view(NOW)).unwrap();
        view.contains("\"action\":\"Scan\"")
    };
    assert!(places().iter().all(has_one));
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        for (name, model) in samples(platform).all() {
            assert!(!has_one(&model), "{name}");
        }
    }
}

fn shown(model: &Model) -> Option<Trouble> {
    let view = serde_json::to_string(&model.view(NOW)).unwrap();
    let mut all = Trouble::ALL.iter().copied();
    all.find(|trouble| {
        let mut sentences = Language::English.trouble(*trouble).into_iter();
        sentences.all(|sentence| {
            let sentence = serde_json::to_string(sentence).unwrap();
            view.contains(&sentence)
        })
    })
}

#[test]
fn each_wrong_code_is_explained_without_repeating_it() {
    for mut model in places() {
        for (text, expected) in [
            ("https://example.com/evil", Trouble::ScanForeign),
            ("RCLINC 9 later", Trouble::ScanNewer),
            ("RCLINC 1 evil", Trouble::ScanDamaged),
        ] {
            assert_eq!(scan(&mut model, text), []);
            assert_eq!(shown(&model), Some(expected));
            let view = serde_json::to_string(&model.view(NOW)).unwrap();
            assert!(!view.contains("evil") && !view.contains("later"), "{view}");
        }
    }
}

#[test]
fn the_camera_is_explained_if_the_user_does_not_allow_it() {
    let [mut model, _] = places();
    let camera = |grant| {
        let permits = [(Permit::Camera, grant)].into();
        Input::Phone(Phone {
            permits,
            ..Phone::default()
        })
    };
    // Nobody has asked yet, so there is nothing to explain.
    model.handle(camera(Grant::Open), NOW);
    assert_eq!(shown(&model), None);
    act(&mut model, Action::Scan);
    model.handle(camera(Grant::Open), NOW);
    assert_eq!(shown(&model), Some(Trouble::CameraOpen));
    act(&mut model, Action::Scan);
    model.handle(camera(Grant::Refused), NOW);
    assert_eq!(shown(&model), Some(Trouble::CameraRefused));
    // The system would not ask any more.
    assert_eq!(act(&mut model, Action::Scan), []);
    assert_eq!(act(&mut model, Action::OpenSystem), [Effect::OpenSystem]);
    act(&mut model, Action::Scan);
    model.handle(camera(Grant::Given), NOW);
    assert_eq!(shown(&model), None);
    assert!(matches!(
        &act(&mut model, Action::Scan)[..],
        [Effect::Scan { .. }]
    ));
    model.handle(Input::NotScanned("in use".to_owned()), NOW);
    assert_eq!(shown(&model), Some(Trouble::CameraFailed));
    act(&mut model, Action::Go(Tab::Recent));
}
