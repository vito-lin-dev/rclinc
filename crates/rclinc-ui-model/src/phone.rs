//! What only phones have: questions of the system, sending what was copied in other apps, and a
//! connection that lasts while the app is not in front.

use std::{collections::BTreeMap, time::Duration};

use rclinc_client::GroupReport;
use serde::{Deserialize, Serialize};

use crate::{
    Action, Change, Effect, Language, Model,
    text::{Text, Trouble, Words},
    view::{Block, Button, Item, Line, Notice, Style},
};

/// Something that needs the consent of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permit {
    /// Talking to devices in the same network.
    LocalNetwork,
    /// Using the camera, only to scan a QR code.
    Camera,
    /// Showing notifications. Android 13 and later ask about that.
    Notifications,
}

/// What the user has said about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    /// Yes.
    Given,
    /// Nothing so far, or no, but the system would ask again.
    Open,
    /// No, and the system does not ask any more.
    Refused,
}

/// How things are with the phone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Phone {
    /// What the user has said. Without an entry, this version of the system asks nobody.
    pub permits: BTreeMap<Permit, Grant>,
    /// What another app has put into the clipboard, as long as the app is in front and has not
    /// sent it yet. Android tells this much without telling the user that it was read.
    pub clip: Option<Clip>,
}

/// What can be known about the clipboard without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clip {
    /// Something that can be sent.
    Sendable,
    /// The app it is from wants nobody to keep it.
    Private,
    /// An image. A small window sends it, because that can take a moment and lead to a question.
    Image,
    /// Neither a text nor an image.
    Other,
}

/// What has become of something that the user wanted to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It is on its way to so many devices, at least to one.
    Sent(usize),
    /// Nobody is connected. It goes out as soon as somebody is.
    Waiting,
    /// This device does not belong to others yet.
    NotSetUp,
    /// The app it is from wants nobody to keep it (S5).
    Private,
    /// There is nothing in it.
    Empty,
    /// It is larger than rclinc shares.
    TooLarge,
    /// It is an image that is larger than rclinc shares.
    ImageTooLarge,
    /// The user does not share images.
    ImagesOff,
    /// The user has decided against it.
    Canceled,
    /// Neither a text nor an image.
    Other,
    /// Nothing is shared at the moment.
    Paused,
    /// The user has chosen that this device only receives.
    ReceiveOnly,
    /// Something else is wrong, for the technical details.
    Failed(String),
}

/// What to tell the user about an [`Outcome`], outside of the page.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Receipt {
    /// The result.
    pub title: String,
    /// What that means, which may be nothing.
    pub body: String,
    /// On the button that leads to the app, if it has to be opened.
    pub open: Option<String>,
}

/// Explains an outcome where there is no page, such as after sharing from another app.
pub fn receipt(language: Language, outcome: &Outcome) -> Receipt {
    let words = Words {
        language,
        on_phone: true,
    };
    let (title, body) = outcome.texts(words);
    Receipt {
        title,
        body: body.unwrap_or_default().to_owned(),
        open: (*outcome == Outcome::NotSetUp).then(|| words.text(Text::SendStart).to_owned()),
    }
}

/// What to ask about an image that is larger than rclinc shares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    /// What it is about.
    pub title: String,
    /// What can be done.
    pub body: String,
    /// On the button that sends a smaller copy.
    pub yes: String,
    /// On the one that sends nothing.
    pub no: String,
    /// At the box for not being asked again.
    pub remember: String,
}

/// Asks what to do with an image that is too large.
pub fn about_large_image(language: Language) -> Question {
    let say = |text: Text| language.text(text).to_owned();
    Question {
        title: say(Text::LargeTitle),
        body: say(Text::LargeBody),
        yes: say(Text::LargeShrink),
        no: say(Text::LargeRefuse),
        remember: say(Text::LargeRemember),
    }
}

/// What to tell after the user has pressed the button of [`arrival`].
pub fn copied(language: Language, was_there: bool) -> Receipt {
    let text = match was_there {
        true => Text::ArrivedDone,
        false => Text::ArrivedGone,
    };
    Receipt {
        title: language.text(text).to_owned(),
        ..Receipt::default()
    }
}

/// Tells that something has arrived which Android does not let the app put into the clipboard
/// now. The user can, by pressing the button.
pub fn arrival(language: Language) -> Notice {
    let say = |text: Text| language.text(text).to_owned();
    Notice {
        title: say(Text::ArrivedTitle),
        body: say(Text::ArrivedBody),
        button: say(Text::ArrivedCopy),
    }
}

impl Outcome {
    /// In one sentence, and what else there is to say.
    fn texts(&self, words: Words) -> (String, Option<&'static str>) {
        let (title, body) = match self {
            Self::Sent(1) => (Text::SentOne, None),
            Self::Sent(count) => {
                let count = [("count", &*count.to_string())];
                return (words.fill(Text::SentMany, &count), None);
            }
            Self::Waiting => (Text::SentLater, Some(Text::SentLaterBody)),
            Self::NotSetUp => (Text::SendSetUp, Some(Text::SendSetUpBody)),
            Self::Private => (Text::SendNothing, Some(Text::SendPrivate)),
            Self::Empty => (Text::SendNothing, Some(Text::SendEmpty)),
            Self::TooLarge => (Text::SendNothing, Some(Text::SendTooLarge)),
            Self::ImageTooLarge => (Text::SendNothing, Some(Text::SendImageTooLarge)),
            Self::ImagesOff => (Text::SendNothing, Some(Text::SendImagesOff)),
            Self::Canceled => (Text::SendNothing, None),
            Self::Other => (Text::SendNothing, Some(Text::SendOther)),
            Self::Paused => (Text::SendNothing, Some(Text::SendPaused)),
            Self::ReceiveOnly => (Text::SendNothing, Some(Text::SendReceiveOnly)),
            Self::Failed(_) => (Text::SendNothing, Some(Text::SendFailed)),
        };
        (words.text(title).to_owned(), body.map(|it| words.text(it)))
    }
}

impl Model {
    /// What the notification says that Android wants as long as a phone stays connected.
    pub(crate) fn keeping(&self, state: &str) -> Option<Notice> {
        let is_member = self
            .status
            .as_ref()
            .is_some_and(|status| status.group == GroupReport::Member);
        let keeps = self.is_phone() && self.settings.keep_connected && is_member;
        keeps.then(|| Notice {
            title: self.words().text(Text::KeepTitle).to_owned(),
            body: state.to_owned(),
            button: self.words().text(Text::KeepStop).to_owned(),
        })
    }

    /// Takes what is new about the phone, and sends what is in the clipboard if the user wants
    /// that whenever the app is opened.
    pub(crate) fn take_phone(&mut self, phone: Phone) -> Vec<Effect> {
        let had_clip = self.phone.clip.is_some();
        self.phone = phone;
        self.explain_camera();
        let is_new = !had_clip && self.has_something();
        match is_new && self.settings.send_on_open && self.can_send() {
            true => vec![Effect::SendClipboard],
            false => Vec::new(),
        }
    }

    /// The user wants the phone to stay connected, or not any more.
    pub(crate) fn set_keep(&self, on: bool) -> Vec<Effect> {
        let mut effects = vec![Effect::Save(Change::KeepConnected(on))];
        // It also works if the user says no, but then nobody sees that it does.
        if on && self.missing(Permit::Notifications) == Some(Trouble::NotificationsOpen) {
            effects.push(Effect::AskPermit(Permit::Notifications));
        }
        effects
    }

    fn has_something(&self) -> bool {
        matches!(self.phone.clip, Some(Clip::Sendable | Clip::Image))
    }

    fn can_send(&self) -> bool {
        let status = self.status.as_ref();
        status.is_some_and(|status| status.group == GroupReport::Member)
    }

    /// The user wants to send what is in the clipboard.
    pub(crate) fn send_clipboard(&mut self) -> Vec<Effect> {
        match self.can_send() && self.has_something() {
            true => vec![Effect::SendClipboard],
            false => Vec::new(),
        }
    }

    /// Something was sent, or why not. That may also come from outside of the page.
    pub(crate) fn has_sent(&mut self, outcome: &Outcome, now: Duration) {
        if *outcome == Outcome::NotSetUp {
            self.was_sending = true;
            return;
        }
        let (title, body) = outcome.texts(self.words());
        let text = match body {
            Some(body) => format!("{title} {body}"),
            None => title,
        };
        self.say(text, now);
    }

    /// Offers to send what is in the clipboard.
    pub(crate) fn about_clipboard(&self, blocks: &mut Vec<Block>) {
        let words = self.words();
        match self.phone.clip {
            Some(Clip::Sendable | Clip::Image) => {
                blocks.push(Block::Hint {
                    text: Line::new(words.text(Text::ClipNew)),
                });
                blocks.push(Block::Buttons {
                    buttons: vec![Button {
                        label: Line::new(words.text(Text::ClipSend)),
                        name: None,
                        action: Action::SendClipboard,
                        style: Style::Main,
                        selected: false,
                    }],
                });
            }
            Some(Clip::Private) => blocks.push(Block::Hint {
                text: Line::new(words.text(Text::SendPrivate)),
            }),
            Some(Clip::Other) | None => {}
        }
    }

    /// Reminds of what the user wanted to send before this device was set up.
    pub(crate) fn about_sending(&self, blocks: &mut Vec<Block>) {
        if self.was_sending {
            blocks.push(Block::Message {
                text: Line::new(self.words().text(Text::SendAfterwards)),
            });
        }
    }

    /// What is missing, if the user has not agreed.
    pub(crate) fn missing(&self, permit: Permit) -> Option<Trouble> {
        match (permit, self.phone.permits.get(&permit)?) {
            (_, Grant::Given) | (Permit::Camera, _) => None,
            (Permit::Notifications, Grant::Open) => Some(Trouble::NotificationsOpen),
            (Permit::Notifications, Grant::Refused) => Some(Trouble::NotificationsRefused),
            (Permit::LocalNetwork, Grant::Open) => Some(Trouble::LocalNetworkOpen),
            (Permit::LocalNetwork, Grant::Refused) => Some(Trouble::LocalNetworkRefused),
        }
    }

    /// Explains what the system is going to ask, before it does. Devices can also meet over the
    /// internet, so nobody has to agree.
    pub(crate) fn about_local_network(&self, blocks: &mut Vec<Block>) {
        if let Some(trouble) = self.missing(Permit::LocalNetwork) {
            blocks.push(self.problem_block(&trouble.into()));
        }
    }

    /// What helps with a finding of the check, if that is for the user to allow.
    pub(crate) fn with_permit(&self, kind: &str, item: Item) -> Item {
        let trouble = match kind {
            "local_network" => self.missing(Permit::LocalNetwork),
            "notifications" => self.missing(Permit::Notifications),
            "camera" => match self.phone.permits.get(&Permit::Camera) {
                Some(Grant::Refused) => Some(Trouble::CameraRefused),
                _ => None,
            },
            _ => None,
        };
        match trouble {
            Some(trouble) => self.with_problem(&trouble.into(), item),
            None => item,
        }
    }

    /// The buttons of those problems that only a phone has.
    pub(crate) fn phone_remedy(trouble: Trouble) -> Option<Vec<(Text, Action)>> {
        Some(vec![match trouble {
            Trouble::KeyLost => (Text::StartOver, Action::AskStartOver),
            Trouble::LocalNetworkOpen => (Text::Allow, Action::Allow(Permit::LocalNetwork)),
            Trouble::NotificationsOpen => (Text::Allow, Action::Allow(Permit::Notifications)),
            Trouble::LocalNetworkRefused
            | Trouble::CameraRefused
            | Trouble::NotificationsRefused => (Text::OpenSystem, Action::OpenSystem),
            Trouble::CameraOpen
            | Trouble::CameraFailed
            | Trouble::ScanForeign
            | Trouble::ScanNewer
            | Trouble::ScanDamaged
            | Trouble::ScanOwn => (Text::ScanAgain, Action::Scan),
            _ => return None,
        }])
    }
}
