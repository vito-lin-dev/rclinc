//! What each page looks like.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use rclinc_client::{
    ExtensionReport, GroupReport, HistoryReport, ImageReport, ImageState, PairingReport,
    PeerReport, StatusReport,
};
use rclinc_core::{DeviceId, Direction, VersionGap, v2::DeviceKind};

use crate::{
    effect::{Action, Check, Extension, Owner, Page, Platform, Step, Tab},
    model::{CODE, ID, Link, Model, NAME, Offer, Problem, SEARCH, Stage, milliseconds},
    notes,
    phone::Permit,
    qr::halves,
    settings::LargeImages,
    text::{Language, Text, Trouble},
    updates::Search,
    view::{Block, Button, Details, Icon, Item, Line, Mood, Picture, Style, Tray, TrayItem, View},
};

/// How much of a recent copy is shown, in columns.
const PREVIEW: usize = 80;

fn line(text: impl AsRef<str>) -> Line {
    Line::new(text.as_ref())
}

fn button(label: impl AsRef<str>, action: Action) -> Button {
    Button {
        label: line(label),
        name: None,
        action,
        style: Style::Normal,
        selected: false,
    }
}

fn main_button(label: impl AsRef<str>, action: Action) -> Button {
    Button {
        style: Style::Main,
        ..button(label, action)
    }
}

fn danger(label: impl AsRef<str>, action: Action) -> Button {
    Button {
        style: Style::Danger,
        ..button(label, action)
    }
}

fn choice(label: &str, action: Action, selected: bool) -> Button {
    Button {
        selected,
        ..button(label, action)
    }
}

fn text(text: impl AsRef<str>) -> Block {
    Block::Text { text: line(text) }
}

fn hint(text: impl AsRef<str>) -> Block {
    Block::Hint { text: line(text) }
}

fn title(text: impl AsRef<str>) -> Block {
    Block::Title { text: line(text) }
}

fn heading(text: impl AsRef<str>) -> Block {
    Block::Heading { text: line(text) }
}

/// The name of a language on a page.
fn page_language(language: Language) -> &'static str {
    match language {
        Language::English => "en",
        Language::Chinese => "zh-Hant",
    }
}

/// What a window shows whose program cannot start, because an older one does not end.
pub fn blocked(language: Language) -> View {
    let [what, why, fix] = language.trouble(Trouble::StillOpen);
    View {
        language: page_language(language),
        page: "Blocked".to_owned(),
        tabs: Vec::new(),
        blocks: vec![
            title("rclinc"),
            Block::Problem {
                what: line(what),
                why: line(why),
                fix: line(fix),
                buttons: vec![button(language.text(Text::TrayQuit), Action::Quit)],
                details: None,
            },
        ],
    }
}

/// How things are, in one sentence.
struct Sentence {
    mood: Mood,
    text: String,
    hint: Option<Text>,
}

impl Model {
    fn say_text(&self, text: Text) -> &'static str {
        self.words().text(text)
    }

    /// What is in the window now.
    pub fn view(&self, now: Duration) -> View {
        let mut blocks = Vec::new();
        let page = match &self.page {
            Page::Tab(tab) => {
                self.tab(*tab, now, &mut blocks);
                format!("{tab:?}")
            }
            Page::Setup(step) => {
                self.setup(*step, now, &mut blocks);
                format!("Setup{step:?}")
            }
            Page::Adding => {
                self.adding(now, &mut blocks);
                "Adding".to_owned()
            }
            Page::Moving => {
                self.moving(now, &mut blocks);
                "Moving".to_owned()
            }
            Page::Accepting => {
                self.accepting(&mut blocks);
                "Accepting".to_owned()
            }
            Page::Removing(device) => {
                self.removing(*device, &mut blocks);
                "Removing".to_owned()
            }
            Page::Clearing => {
                self.clearing(&mut blocks);
                "Clearing".to_owned()
            }
            Page::StartingOver => {
                self.starting_over(&mut blocks);
                "StartingOver".to_owned()
            }
            Page::Replacing => {
                self.replacing(now, &mut blocks);
                "Replacing".to_owned()
            }
            Page::RemovingExtension => {
                self.removing_extension(now, &mut blocks);
                "RemovingExtension".to_owned()
            }
            Page::AllowingExtensions => {
                let texts = [Text::AllowExtensionsTitle, Text::AllowExtensionsWhat];
                let main = (Text::FixTurnOn, Action::EnableExtension);
                self.question(texts, main, now, &mut blocks);
                "AllowingExtensions".to_owned()
            }
            Page::LoggingOut => {
                let texts = [Text::LogOutTitle, Text::LogOutWhat, Text::LogOutThen];
                let main = (Text::FixLogOut, Action::LogOut);
                self.question(texts, main, now, &mut blocks);
                "LoggingOut".to_owned()
            }
            Page::Closing => {
                blocks.push(title(self.say_text(Text::NoticeClosed)));
                blocks.push(text(self.say_text(Text::NoticeClosedBody)));
                blocks.push(Block::Buttons {
                    buttons: vec![main_button(self.say_text(Text::Dismiss), Action::Dismiss)],
                });
                "Closing".to_owned()
            }
            Page::Quitting => {
                self.quitting(&mut blocks);
                "Quitting".to_owned()
            }
        };
        View {
            language: page_language(self.language()),
            page,
            tabs: self.tabs(),
            blocks,
        }
    }

    /// The parts of the main window, as soon as there is something to see there.
    fn tabs(&self) -> Vec<Button> {
        let Page::Tab(current) = self.page else {
            return Vec::new();
        };
        if self.status.is_none() {
            return Vec::new();
        }
        let tabs = [
            (Tab::Recent, Text::TabRecent),
            (Tab::Devices, Text::TabDevices),
            (Tab::Check, Text::TabCheck),
            (Tab::Settings, Text::TabSettings),
        ];
        tabs.into_iter()
            .map(|(tab, text)| choice(self.say_text(text), Action::Go(tab), tab == current))
            .collect()
    }

    /// The icon and its menu.
    pub fn tray(&self, now: Duration) -> Tray {
        let Sentence { mood, text, .. } = self.sentence(now);
        let has_problem = mood == Mood::Bad || self.unreadable.is_some() || self.is_deaf();
        let icon = match mood {
            _ if has_problem => Icon::Problem,
            Mood::Paused => Icon::Paused,
            _ => Icon::Normal,
        };
        let status = self.status.as_ref().filter(|_| self.link == Link::Up);
        let is_member = status.is_some_and(|status| status.group == GroupReport::Member);
        let is_paused = status.is_some_and(|status| status.pause.is_some());
        let item = |text, action| TrayItem {
            label: line(self.say_text(text)),
            action,
        };
        let pause = |minutes| (is_member && !is_paused).then_some(Action::Pause(minutes));
        let notice = self.keeping(&text);
        let items = vec![
            TrayItem {
                label: line(text),
                action: None,
            },
            item(Text::TrayOpen, Some(Action::Open)),
            item(Text::TrayPauseFive, pause(Some(5))),
            item(Text::TrayPauseHour, pause(Some(60))),
            item(Text::TrayPauseOpen, pause(None)),
            item(Text::Resume, is_paused.then_some(Action::Resume)),
            item(Text::TrayQuit, Some(Action::AskQuit)),
        ];
        Tray {
            icon,
            items,
            notice,
            fetch_on_metered: self.settings.fetch_on_metered,
        }
    }

    /// Whether the clipboard does not work as it should.
    fn is_deaf(&self) -> bool {
        self.clipboard_problem().is_some()
    }

    fn clipboard_problem(&self) -> Option<&String> {
        let clipboard = self.status.as_ref()?.clipboard.as_ref()?;
        clipboard.degraded.as_ref()
    }

    fn sentence(&self, now: Duration) -> Sentence {
        let say = |mood, text: Text, hint| Sentence {
            mood,
            text: self.say_text(text).to_owned(),
            hint,
        };
        let trouble = |trouble| Sentence {
            mood: Mood::Bad,
            text: self.words().trouble(trouble)[0].to_owned(),
            hint: None,
        };
        let status = match (&self.link, &self.status) {
            (Link::Down(problem), _) => return trouble(problem.trouble),
            (Link::Starting, _) if self.around.is_new => {
                return say(Mood::Quiet, Text::StateSetUp, None);
            }
            (Link::Lost, _) => return say(Mood::Busy, Text::StateReconnecting, None),
            (Link::Starting, _) | (Link::Up, None) => {
                return say(Mood::Busy, Text::StateStarting, None);
            }
            (Link::Up, Some(status)) => status,
        };
        match status.group {
            GroupReport::None => return say(Mood::Quiet, Text::StateSetUp, None),
            GroupReport::Joining(_) => {
                return say(Mood::Busy, Text::StateJoining, Some(Text::StateJoiningHint));
            }
            GroupReport::Revoked => return trouble(Trouble::Removed),
            GroupReport::Member => {}
        }
        if status.dropped_clock_exhausted > 0 {
            return trouble(Trouble::Exhausted);
        }
        if let Some(pause) = status.pause {
            let hint = Some(Text::StatePausedHint);
            let left = pause
                .until
                .map(|until| until.saturating_sub(milliseconds(now)));
            return match left {
                None => say(Mood::Paused, Text::StatePaused, hint),
                Some(left) => {
                    let time = self.minutes(Duration::from_millis(left));
                    Sentence {
                        mood: Mood::Paused,
                        text: self.words().fill(Text::StatePausedFor, &[("time", &time)]),
                        hint,
                    }
                }
            };
        }
        if status.members <= 1 {
            return say(Mood::Quiet, Text::StateAlone, Some(Text::StateAloneHint));
        }
        let one_way = match status.direction {
            Direction::Both => None,
            Direction::SendOnly => Some(Text::StateOnlySends),
            Direction::ReceiveOnly => Some(Text::StateOnlyReceives),
        };
        match status.online {
            0 => say(Mood::Quiet, Text::StateNobody, Some(Text::StateNobodyHint)),
            1 => say(Mood::Good, Text::StateOne, one_way),
            count => Sentence {
                mood: Mood::Good,
                text: self
                    .words()
                    .fill(Text::StateMany, &[("count", &count.to_string())]),
                hint: one_way,
            },
        }
    }

    /// A time in minutes, rounded up, so that it never says zero.
    fn minutes(&self, time: Duration) -> String {
        let minutes = time.as_secs().div_ceil(60).max(1);
        let (hours, rest) = (minutes / 60, minutes % 60);
        match (hours, minutes) {
            (0, 1) => self.say_text(Text::MinuteOne).to_owned(),
            (0, _) => self.count(Text::Minutes, minutes),
            _ => self.words().fill(
                Text::Hours,
                &[
                    ("hours", &hours.to_string()),
                    ("minutes", &rest.to_string()),
                ],
            ),
        }
    }

    fn count(&self, text: Text, count: u64) -> String {
        self.words().fill(text, &[("count", &count.to_string())])
    }

    /// Three sentences and the buttons that help.
    pub(crate) fn problem_block(&self, problem: &Problem) -> Block {
        let [what, why, fix] = self.words().trouble(problem.trouble);
        let is_moving = self.page == Page::Moving;
        let on_phone = Self::phone_remedy(problem.trouble);
        let buttons = match problem.trouble {
            _ if on_phone.is_some() => on_phone.unwrap_or_default(),
            Trouble::ServiceStopped | Trouble::ServiceForeign => {
                vec![(Text::FixStart, Action::StartService)]
            }
            // The other copy may have been removed.
            Trouble::ServiceFailed if self.can_replace() => vec![
                (Text::TryAgain, Action::StartService),
                (Text::FixReplace, Action::AskReplace),
            ],
            Trouble::ServiceFailed | Trouble::ServiceOlderPlace | Trouble::ServiceOlderManual => {
                vec![(Text::TryAgain, Action::StartService)]
            }
            Trouble::ServiceOlder => vec![(Text::FixRestart, Action::RestartService)],
            Trouble::ServiceOlderCopy => vec![(Text::FixReplace, Action::AskReplace)],
            Trouble::ReplaceFailed => vec![(Text::TryAgain, Action::Replace)],
            Trouble::Removed => vec![
                (Text::MoveStart, Action::AskMove),
                (Text::StartOver, Action::AskStartOver),
            ],
            Trouble::Exhausted | Trouble::Refused => {
                vec![(Text::StartOver, Action::AskStartOver)]
            }
            Trouble::Clipboard | Trouble::OldExtension => vec![(Text::FixCheck, Action::Check)],
            Trouble::ExtensionCovered => {
                vec![(Text::FixRemoveExtension, Action::AskRemoveExtension)]
            }
            Trouble::ExtensionNotRemoved => vec![(Text::TryAgain, Action::RemoveExtension)],
            Trouble::ExtensionLogin => vec![(Text::FixLogOut, Action::AskLogOut)],
            Trouble::ExtensionOff => vec![(Text::FixTurnOn, Action::EnableExtension)],
            Trouble::ExtensionMissing => vec![(Text::Download, Action::Download)],
            Trouble::ExtensionKept | Trouble::ExtensionFails => {
                vec![(Text::CheckRun, Action::Check)]
            }
            Trouble::NobodyFound => vec![
                (Text::TryAgain, Action::JoinAgain),
                (Text::FixOther, Action::OtherNetwork(true)),
            ],
            Trouble::SearchOff => vec![(Text::FixOther, Action::OtherNetwork(true))],
            Trouble::NobodyReachable
            | Trouble::Unreachable
            | Trouble::WrongDevice
            | Trouble::JoinImpossible => vec![(Text::TryAgain, Action::JoinAgain)],
            Trouble::NobodyOpen | Trouble::WrongCode | Trouble::Interrupted if is_moving => {
                vec![(Text::FixCode, Action::AskMove)]
            }
            Trouble::NobodyOpen | Trouble::WrongCode | Trouble::Interrupted => {
                vec![(Text::FixCode, Action::Setup(Step::Join))]
            }
            Trouble::CodeExpired | Trouble::AddFailed => vec![(Text::AddNewCode, Action::Add)],
            Trouble::CheckFailed => vec![(Text::TryAgain, Action::Check)],
            Trouble::UpdateOffline
            | Trouble::UpdateSlow
            | Trouble::UpdateLimit
            | Trouble::UpdateNone
            | Trouble::UpdateStrange => vec![(Text::Download, Action::Download)],
            Trouble::StartOverFailed if is_moving => vec![(Text::TryAgain, Action::JoinAgain)],
            Trouble::StartOverFailed => vec![(Text::TryAgain, Action::AskStartOver)],
            Trouble::RequestFailed if self.page == Page::Adding => {
                vec![(Text::TryAgain, Action::Add)]
            }
            // There, this would leave the page.
            _ if is_moving => vec![(Text::Dismiss, Action::AskMove)],
            _ => vec![(Text::Dismiss, Action::Dismiss)],
        };
        let buttons = buttons.into_iter();
        let details = problem.details.as_ref().map(|details| Details {
            label: line(self.say_text(Text::Details)),
            lines: details.lines().map(line).collect(),
        });
        Block::Problem {
            what: line(what),
            why: line(why),
            fix: line(fix),
            buttons: buttons
                .map(|(text, action)| button(self.say_text(text), action))
                .collect(),
            details,
        }
    }

    /// What the user has just done, and what has become of it. Returns whether something is
    /// still going on, so that nothing else can be started.
    fn aftermath(&self, now: Duration, blocks: &mut Vec<Block>) -> bool {
        if let Some(problem) = &self.problem {
            blocks.push(self.problem_block(problem));
        }
        if let Some(message) = self.message(now) {
            blocks.push(Block::Message {
                text: line(message),
            });
        }
        if let Some(busy) = self.busy {
            blocks.push(Block::Working {
                text: line(self.say_text(busy)),
            });
        }
        self.busy.is_some()
    }

    /// That there is a new version, and where. Nothing of this comes from the answer but the
    /// number (S24).
    fn new_version_block(&self) -> Option<Block> {
        let version = self.new_version()?.to_string();
        let title = [("version", version.as_str())];
        Some(Block::Notice {
            title: line(self.words().fill(Text::UpdateNew, &title)),
            lines: vec![line(self.say_text(Text::UpdateHow))],
            buttons: vec![
                button(self.say_text(Text::UpdateSkip), Action::SkipUpdate),
                main_button(self.say_text(Text::Download), Action::Download),
            ],
        })
    }

    /// That the app should not stay where it is.
    fn image_block(&self) -> Option<Block> {
        self.around.in_image.then(|| Block::Notice {
            title: line(self.say_text(Text::ImageTitle)),
            lines: [Text::ImageHow, Text::ImageWhy]
                .map(|text| line(self.say_text(text)))
                .to_vec(),
            buttons: Vec::new(),
        })
    }

    fn tab(&self, tab: Tab, now: Duration, blocks: &mut Vec<Block>) {
        if tab == Tab::Recent {
            blocks.extend(self.image_block());
            blocks.extend(self.new_version_block());
        }
        if let Some(reason) = &self.unreadable {
            blocks.push(self.problem_block(&Problem {
                trouble: Trouble::SettingsUnreadable,
                details: Some(reason.clone()),
            }));
        }
        let is_busy = self.aftermath(now, blocks);
        let status = self.status.as_ref();
        let group = status.map(|status| status.group);
        if tab == Tab::Recent || self.link != Link::Up {
            self.how_things_are(now, blocks);
        }
        let Some(status) = status else {
            return;
        };
        match tab {
            Tab::Recent if group == Some(GroupReport::Member) => self.recent(status, blocks),
            Tab::Recent => {}
            Tab::Devices => self.devices(status, is_busy, blocks),
            Tab::Check => self.check(now, is_busy, blocks),
            Tab::Settings => self.settings(now, is_busy, blocks),
        }
    }

    fn how_things_are(&self, now: Duration, blocks: &mut Vec<Block>) {
        if let Link::Down(problem) = &self.link {
            blocks.push(self.problem_block(problem));
            return;
        }
        let status = self.status.as_ref().filter(|_| self.link == Link::Up);
        if status.is_some_and(|status| status.group == GroupReport::Revoked) {
            blocks.push(self.problem_block(&Trouble::Removed.into()));
            return;
        }
        if status.is_some_and(|status| status.dropped_clock_exhausted > 0) {
            blocks.push(self.problem_block(&Trouble::Exhausted.into()));
            return;
        }
        if let Some(reason) = self.clipboard_problem().filter(|_| status.is_some()) {
            let extension = self.diagnosis.as_ref();
            let extension = extension.and_then(|diagnosis| diagnosis.extension);
            let problem = match self.extension_problem() {
                Some(problem) => with_details(problem, reason),
                None => Problem {
                    trouble: match extension {
                        Some(ExtensionReport::Older) => Trouble::OldExtension,
                        _ => Trouble::Clipboard,
                    },
                    details: Some(reason.clone()),
                },
            };
            blocks.push(self.problem_block(&problem));
        }
        let sentence = self.sentence(now);
        blocks.push(Block::State {
            mood: sentence.mood,
            text: line(sentence.text),
            hint: sentence.hint.map(|hint| line(self.say_text(hint))),
        });
        let Some(status) = status.filter(|status| status.group == GroupReport::Member) else {
            return;
        };
        let buttons = if status.pause.is_some() {
            vec![main_button(self.say_text(Text::Resume), Action::Resume)]
        } else {
            let pause = |text, name, minutes| Button {
                name: Some(line(self.say_text(name))),
                ..button(self.say_text(text), Action::Pause(minutes))
            };
            let mut buttons = vec![
                pause(Text::PauseFive, Text::TrayPauseFive, Some(5)),
                pause(Text::PauseHour, Text::TrayPauseHour, Some(60)),
                pause(Text::PauseOpen, Text::TrayPauseOpen, None),
            ];
            if status.members <= 1 {
                buttons = vec![main_button(self.say_text(Text::AddTitle), Action::Add)];
            } else {
                blocks.push(hint(self.say_text(Text::PauseLabel)));
            }
            buttons
        };
        blocks.push(Block::Buttons { buttons });
    }

    fn recent(&self, status: &StatusReport, blocks: &mut Vec<Block>) {
        self.about_clipboard(blocks);
        blocks.push(heading(self.say_text(Text::RecentTitle)));
        let not_shared = status
            .dropped_sensitive
            .saturating_add(status.dropped_too_large);
        match not_shared {
            0 => {}
            1 => blocks.push(hint(self.say_text(Text::NotSharedOne))),
            count => blocks.push(hint(self.count(Text::NotSharedMany, count))),
        }
        if self.copies.is_empty() {
            blocks.push(text(self.say_text(Text::RecentEmpty)));
            return;
        }
        blocks.push(hint(self.say_text(Text::RecentHint)));
        blocks.push(Block::Field {
            id: SEARCH,
            label: line(self.say_text(Text::RecentSearch)),
            value: line(&self.search),
            digits: false,
            submit: None,
            change: Some(Action::Search),
        });
        blocks.push(Block::Buttons {
            buttons: vec![button(self.say_text(Text::ClearAll), Action::AskClear)],
        });
        let wanted = self.search.to_lowercase();
        let matches = |copy: &&HistoryReport| {
            let text = match copy.image {
                Some(image) => self.image_title(image),
                None => self.text_of(copy).unwrap_or_default().to_owned(),
            };
            wanted.is_empty()
                || text.to_lowercase().contains(&wanted)
                || copy.origin.to_lowercase().contains(&wanted)
        };
        let copies = self.copies.iter().filter(matches);
        let items = copies.map(|copy| match copy.image {
            Some(image) => self.image_item(copy, image),
            None => self.copy_item(copy),
        });
        let items: Vec<_> = items.collect();
        if items.is_empty() {
            blocks.push(text(self.say_text(Text::RecentNoMatch)));
            return;
        }
        blocks.push(Block::List {
            label: line(self.say_text(Text::RecentTitle)),
            items,
        });
    }

    /// The text of a recent copy, if it may be shown.
    fn text_of<'a>(&'a self, copy: &'a HistoryReport) -> Option<&'a str> {
        let shown = copy.text.as_ref().filter(|_| !self.settings.hide_previews);
        let shown = shown.or_else(|| self.revealed.get(&copy.hash));
        shown.map(|text| text.as_str())
    }

    fn image_title(&self, image: ImageReport) -> String {
        let (width, height) = (image.width.to_string(), image.height.to_string());
        self.words()
            .fill(Text::EntryImage, &[("width", &width), ("height", &height)])
    }

    /// Where a copy comes from, and its size.
    fn detail(&self, copy: &HistoryReport) -> String {
        let size = self.size(copy.length);
        self.words().fill(
            Text::EntryDetail,
            &[("device", &copy.origin), ("size", &size)],
        )
    }

    fn image_item(&self, copy: &HistoryReport, image: ImageReport) -> Item {
        let (title, detail) = (self.image_title(image), self.detail(copy));
        let state = match image.state {
            ImageState::Here => None,
            ImageState::Fetching { percent } => {
                let percent = [("percent", &*percent.to_string())];
                Some(self.words().fill(Text::EntryArriving, &percent))
            }
            ImageState::Available => Some(self.say_text(Text::EntryElsewhere).to_owned()),
            ImageState::Unavailable => Some(self.say_text(Text::EntryNowhere).to_owned()),
        };
        let lines: Vec<_> = [Some(detail.clone()), state]
            .into_iter()
            .flatten()
            .collect();
        let text = format!("{title}, {}", lines.join(", "));
        let name = self.words().fill(Text::EntryAgain, &[("text", &text)]);
        let open = Button {
            name: Some(line(name)),
            ..button(&title, Action::Copy(copy.hash.clone()))
        };
        let picture = self.thumbnail(&copy.hash).map(|data| Picture {
            id: copy.hash.clone(),
            data: data.clone(),
        });
        let mut buttons = Vec::new();
        if image.state == ImageState::Here && !self.may_show(&copy.hash) {
            let label = self.say_text(Text::EntryShow);
            buttons.push(Button {
                name: Some(line(format!("{label}: {title}, {detail}"))),
                ..button(label, Action::Reveal(copy.hash.clone()))
            });
        }
        Item {
            mood: matches!(image.state, ImageState::Fetching { .. }).then_some(Mood::Busy),
            picture,
            title: line(title),
            lines: lines.iter().map(line).collect(),
            open: (image.state != ImageState::Unavailable).then_some(open),
            buttons,
            details: None,
        }
    }

    fn copy_item(&self, copy: &HistoryReport) -> Item {
        let detail = self.detail(copy);
        let preview = self.text_of(copy).map(|text| {
            let first = text.lines().find(|line| !line.trim().is_empty());
            Line::cut(first.unwrap_or(text).trim(), PREVIEW)
        });
        let is_hidden = preview.is_none();
        let shown = preview.unwrap_or_else(|| line(self.say_text(Text::EntryHidden)));
        let name = self.words().fill(
            Text::EntryAgain,
            &[("text", &format!("{}, {detail}", shown.as_str()))],
        );
        let mut buttons = Vec::new();
        if is_hidden {
            let label = self.say_text(Text::EntryShow);
            buttons.push(Button {
                name: Some(line(format!("{label}: {detail}"))),
                ..button(label, Action::Reveal(copy.hash.clone()))
            });
        }
        Item {
            title: shown.clone(),
            lines: vec![line(detail)],
            open: Some(Button {
                name: Some(line(name)),
                ..button(shown.as_str(), Action::Copy(copy.hash.clone()))
            }),
            buttons,
            ..Item::default()
        }
    }

    fn size(&self, bytes: usize) -> String {
        match bytes {
            1 => self.say_text(Text::SizeOne).to_owned(),
            0..1024 => self.count(Text::SizeBytes, bytes as u64),
            1024..0x10_0000 => self.count(Text::SizeKilobytes, (bytes as u64).div_ceil(1024)),
            _ => {
                let tenths = (bytes as u64 * 10).div_ceil(0x10_0000);
                let size = format!("{}.{}", tenths / 10, tenths % 10);
                self.words().fill(Text::SizeMegabytes, &[("count", &size)])
            }
        }
    }

    fn devices(&self, status: &StatusReport, is_busy: bool, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::DevicesTitle)));
        let is_member = status.group == GroupReport::Member;
        let items = self.devices.iter().map(|device| {
            let is_own = device.id == status.id;
            self.device_item(device, is_own, is_member && !is_busy)
        });
        let items: Vec<_> = items.collect();
        if let GroupReport::Joining(_) = status.group {
            blocks.push(text(self.say_text(Text::StateJoining)));
            blocks.push(hint(self.say_text(Text::StateJoiningHint)));
        } else if items.is_empty() {
            blocks.push(text(self.say_text(Text::StateSetUp)));
        } else {
            blocks.push(Block::List {
                label: line(self.say_text(Text::DevicesTitle)),
                items,
            });
        }
        if is_member && !is_busy {
            blocks.push(Block::Buttons {
                buttons: vec![main_button(self.say_text(Text::AddTitle), Action::Add)],
            });
        }
        if (is_member || status.group == GroupReport::Revoked) && !is_busy {
            blocks.push(Block::Buttons {
                buttons: vec![button(self.say_text(Text::MoveStart), Action::AskMove)],
            });
        }
    }

    /// The name of a device, with a part of the id if it is not the only one with that name.
    fn shown_name(&self, device: &PeerReport) -> String {
        let name = device.name.as_str();
        let same = self
            .devices
            .iter()
            .filter(|other| other.name == device.name);
        match same.count() {
            0 | 1 => name.to_owned(),
            _ => notes::device(device.id, Some(name)),
        }
    }

    fn device_item(&self, device: &PeerReport, is_own: bool, may_change: bool) -> Item {
        let shown = self.shown_name(device);
        let (mood, state) = match (device.online, &device.path) {
            _ if is_own => (None, Text::ThisComputer),
            (Some(true), Some(path)) if path.relayed => (Some(Mood::Good), Text::DeviceRelay),
            (Some(true), Some(path)) => (Some(Mood::Good), where_is(&path.remote)),
            (Some(true), None) => (Some(Mood::Good), Text::DeviceOnline),
            _ if device.version_gap.is_some() => (Some(Mood::Bad), Text::DeviceOffline),
            _ => (Some(Mood::Quiet), Text::DeviceOffline),
        };
        let mut lines = vec![line(self.say_text(state))];
        // Computers are what most people expect.
        lines.extend(match device.kind {
            DeviceKind::Phone if !is_own => Some(line(self.say_text(Text::DevicePhone))),
            DeviceKind::Tablet if !is_own => Some(line(self.say_text(Text::DeviceTablet))),
            _ => None,
        });
        let mut buttons = Vec::new();
        if let Some(gap) = device.version_gap {
            lines.push(line(self.say_text(Text::DeviceOtherVersion)));
            // A newer version has proven who it is, but any program can be at an address.
            if gap == VersionGap::Other && device.address.is_some() {
                lines.push(line(self.say_text(Text::DeviceOtherProgram)));
            }
            buttons.push(button(self.say_text(Text::Download), Action::Download));
        }
        // Whoever shares no images does not miss any on another device.
        let has_images = self.status.as_ref().and_then(|status| status.images) == Some(true);
        match &device.about {
            Some(about) if has_images && about.protocol == 1 => {
                lines.push(line(self.say_text(Text::DeviceNoImages)));
                buttons.push(button(self.say_text(Text::Download), Action::Download));
            }
            Some(about) if has_images && !about.images => {
                lines.push(line(self.say_text(Text::DeviceImagesOff)));
            }
            _ => {}
        }
        let version = device
            .about
            .as_ref()
            .and_then(|about| about.version.as_ref());
        let version = version.map(|version| {
            let version = [("version", version.as_str())];
            line(self.words().fill(Text::DeviceVersion, &version))
        });
        let introducer = self.name_of(device.introducer);
        let introducer = notes::device(device.introducer, introducer.as_deref());
        let origin = if device.introducer == device.id {
            self.say_text(Text::DeviceFirst).to_owned()
        } else {
            let text = match device.introducer_revoked {
                true => Text::DeviceAddedByRemoved,
                false => Text::DeviceAddedBy,
            };
            self.words().fill(text, &[("device", &introducer)])
        };
        let id = self
            .words()
            .fill(Text::DeviceId, &[("id", &device.id.to_string())]);
        let about = |text| line(self.words().fill(text, &[("name", &shown)]));
        let remove = Button {
            name: Some(about(Text::DeviceRemoveName)),
            ..button(
                self.say_text(Text::DeviceRemove),
                Action::AskRemove(device.id),
            )
        };
        if may_change && !is_own {
            buttons.push(remove);
        }
        Item {
            mood,
            picture: None,
            title: line(&shown),
            lines,
            open: None,
            buttons,
            details: Some(Details {
                label: about(Text::DeviceMore),
                lines: version
                    .into_iter()
                    .chain([line(origin), line(id)])
                    .collect(),
            }),
        }
    }

    /// Connecting this computer to other devices than before: what that means, and the code.
    fn moving(&self, now: Duration, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::MoveTitle)));
        let stage = self.moving.as_ref().map(|moving| moving.stage);
        if stage == Some(Stage::Stranded) {
            blocks.push(text(self.say_text(Text::MoveLeft)));
        }
        if let Link::Down(problem) = &self.link {
            blocks.push(self.problem_block(problem));
        }
        if self.aftermath(now, blocks) {
            return;
        }
        self.about_local_network(blocks);
        let buttons = if stage == Some(Stage::Stranded) {
            self.scanning(blocks);
            blocks.push(text(self.say_text(Text::MoveHow)));
            self.joining(Some(Action::Join), blocks);
            vec![
                button(self.say_text(Text::MoveFirst), Action::Found),
                main_button(self.say_text(Text::JoinStart), Action::Join),
            ]
        } else {
            self.before_moving(blocks);
            self.scanning(blocks);
            blocks.push(text(self.say_text(Text::MoveHow)));
            // Return must not be enough to leave the others.
            self.joining(None, blocks);
            vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                main_button(self.say_text(Text::MoveConfirm), Action::Move),
            ]
        };
        blocks.push(Block::Buttons { buttons });
    }

    /// What will be different afterwards.
    fn before_moving(&self, blocks: &mut Vec<Block>) {
        let Some(status) = &self.status else {
            return;
        };
        if status.group == GroupReport::Revoked {
            blocks.push(text(self.say_text(Text::MoveRemoved)));
            return;
        }
        blocks.push(text(self.say_text(Text::MoveWhat)));
        let others = self.devices.iter().filter(|device| device.id != status.id);
        let items: Vec<_> = others
            .map(|device| Item {
                title: line(self.shown_name(device)),
                ..Item::default()
            })
            .collect();
        if items.is_empty() {
            return;
        }
        blocks.push(text(self.say_text(Text::MoveOthers)));
        blocks.push(Block::List {
            label: line(self.say_text(Text::MoveOthers)),
            items,
        });
        blocks.push(text(self.old_entry(status)));
        blocks.push(hint(self.say_text(Text::MoveHint)));
    }

    /// What the others still list after this computer has got a new identity.
    fn old_entry(&self, status: &StatusReport) -> String {
        let device = notes::device(status.id, Some(status.name.as_str()));
        self.words()
            .fill(Text::StartOverOld, &[("device", &device)])
    }

    fn removing(&self, device: DeviceId, blocks: &mut Vec<Block>) {
        let shown = notes::device(device, self.name_of(device).as_deref());
        blocks.push(title(self.say_text(Text::RemoveTitle)));
        let what = self.words().fill(Text::RemoveWhat, &[("device", &shown)]);
        blocks.push(text(what));
        blocks.push(text(self.say_text(Text::RemoveFinal)));
        if self.aftermath(Duration::MAX, blocks) {
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                danger(self.say_text(Text::DeviceRemove), Action::Remove(device)),
            ],
        });
    }

    fn adding(&self, now: Duration, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::AddTitle)));
        let later = button(self.say_text(Text::AddLater), Action::EndAdding);
        if self.aftermath(now, blocks) {
            return;
        }
        let Some(offer) = &self.offer else {
            blocks.push(Block::Buttons {
                buttons: vec![later],
            });
            return;
        };
        let trouble = match &offer.outcome {
            PairingReport::Paired { device, name } => {
                let name = notes::device(*device, Some(name.as_str()));
                let done = self.words().fill(Text::AddDone, &[("name", &name)]);
                blocks.push(Block::Message { text: line(done) });
                blocks.push(Block::Buttons {
                    buttons: vec![
                        button(self.say_text(Text::AddAnother), Action::Add),
                        main_button(self.say_text(Text::AddFinish), Action::EndAdding),
                    ],
                });
                return;
            }
            PairingReport::Failed(reason) => Some((Trouble::AddFailed, Some(reason.clone()))),
            PairingReport::Expired => Some((Trouble::CodeExpired, None)),
            PairingReport::Waiting if now >= offer.until => Some((Trouble::CodeExpired, None)),
            PairingReport::Waiting => None,
        };
        match trouble {
            Some((trouble, details)) => {
                blocks.push(self.problem_block(&Problem { trouble, details }));
            }
            None => {
                self.about_local_network(blocks);
                self.offer(offer, now, blocks);
            }
        }
        blocks.push(Block::Buttons {
            buttons: vec![later],
        });
    }

    fn offer(&self, offer: &Offer, now: Duration, blocks: &mut Vec<Block>) {
        blocks.push(text(self.say_text(Text::AddHow)));
        blocks.push(Block::Code {
            label: line(self.say_text(Text::CodeLabel)),
            text: line(halves(&offer.code.to_string())),
        });
        let left = offer.until.saturating_sub(now).as_secs();
        let time = match left {
            60.. => format!("{}:{:02}", left / 60, left % 60),
            _ => self.count(Text::Seconds, left),
        };
        let expires = self.words().fill(Text::AddExpires, &[("time", &time)]);
        blocks.push(hint(expires));
        if let Some(invitation) = &offer.invitation {
            self.to_scan(invitation, blocks);
        }
        blocks.push(hint(self.say_text(Text::AddSetUp)));
        if let Some(status) = &self.status {
            blocks.push(Block::Details {
                details: Details {
                    label: line(self.say_text(Text::AddOther)),
                    lines: vec![
                        line(self.say_text(Text::AddOtherHow)),
                        line(status.id.to_string()),
                    ],
                },
            });
        }
    }

    fn check(&self, now: Duration, is_busy: bool, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::CheckTitle)));
        if !is_busy {
            blocks.push(hint(self.say_text(Text::CheckWhat)));
            blocks.push(Block::Buttons {
                buttons: vec![main_button(self.say_text(Text::CheckRun), Action::Check)],
            });
        }
        if let Some(report) = &self.report {
            self.findings(&report.checks, blocks);
            blocks.push(heading(self.say_text(Text::CheckReport)));
            blocks.push(Block::Report {
                label: line(self.say_text(Text::CheckReport)),
                text: Line::several(&report.redacted),
            });
        }
        blocks.push(heading(self.say_text(Text::EventsTitle)));
        if self.events.is_empty() {
            blocks.push(text(self.say_text(Text::EventsEmpty)));
            return;
        }
        let items = self.events.iter().rev().map(|event| Item {
            mood: Some(if event.warning {
                Mood::Bad
            } else {
                Mood::Quiet
            }),
            title: line(notes::event(self.words(), &event.kind)),
            lines: vec![line(self.ago(event.time, now))],
            ..Item::default()
        });
        blocks.push(Block::List {
            label: line(self.say_text(Text::EventsTitle)),
            items: items.collect(),
        });
    }

    fn ago(&self, time: u64, now: Duration) -> String {
        match now.as_secs().saturating_sub(time) {
            0..60 => self.say_text(Text::AgoNow).to_owned(),
            seconds @ 60..3600 => self.count(Text::AgoMinutes, seconds / 60),
            seconds @ 3600..86400 => self.count(Text::AgoHours, seconds / 3600),
            seconds => self.count(Text::AgoDays, seconds / 86400),
        }
    }

    /// One entry for each kind of check, those with a problem first.
    fn findings(&self, checks: &[Check], blocks: &mut Vec<Block>) {
        let mut kinds: Vec<(&str, Vec<&Check>)> = Vec::new();
        for check in checks {
            let kind = match check.check.as_str() {
                // There, the clipboard is what the extension makes of it.
                "extension" if self.around.needs_extension => "clipboard",
                kind => kind,
            };
            match kinds.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, same)) => same.push(check),
                None => kinds.push((kind, vec![check])),
            }
        }
        let is_good = |checks: &[&Check]| checks.iter().all(|check| check.level == "ok");
        // Stable, so the order of the checks stays otherwise.
        kinds.sort_by_key(|(_, checks)| is_good(checks));
        let bad = kinds.iter().filter(|(_, checks)| !is_good(checks)).count();
        blocks.push(Block::State {
            mood: if bad == 0 { Mood::Good } else { Mood::Bad },
            text: match bad {
                0 => line(self.say_text(Text::CheckFine)),
                1 => line(self.say_text(Text::CheckOne)),
                count => line(self.count(Text::CheckMany, count as u64)),
            },
            // On a phone, there is no other.
            hint: self
                .is_other_copy()
                .filter(|_| !self.is_phone())
                .map(|is_other| {
                    line(self.say_text(match is_other {
                        true => Text::CheckOtherCopy,
                        false => Text::CheckOwnCopy,
                    }))
                }),
        });
        let is_bad = |name| {
            let mut kinds = kinds.iter();
            kinds.any(|(kind, checks)| *kind == name && !is_good(checks))
        };
        // Otherwise, there is a button above.
        if is_bad("version") && self.link == Link::Up {
            self.other_version(blocks);
        }
        if is_bad("members") && self.has_other_versions() {
            blocks.push(Block::Buttons {
                buttons: vec![button(self.say_text(Text::Download), Action::Download)],
            });
        }
        let items = kinds.into_iter().map(|(kind, checks)| {
            let is_good = is_good(&checks);
            let mut lines: Vec<_> = checks
                .iter()
                .flat_map(|check| [Some(&check.text), check.advice.as_ref()])
                .flatten()
                .map(line)
                .collect();
            let program = self.diagnosis.as_ref();
            let program = program.and_then(|diagnosis| diagnosis.program.as_ref());
            if let Some(program) = program.filter(|_| kind == "daemon") {
                lines.push(line(program));
            }
            let item = Item {
                mood: Some(if is_good { Mood::Good } else { Mood::Bad }),
                title: line(self.say_text(self.finding(kind, is_good))),
                details: Some(Details {
                    label: line(self.say_text(Text::Details)),
                    lines,
                }),
                ..Item::default()
            };
            match kind {
                "clipboard" if !is_good => self.with_remedy(item),
                kind if !is_good => self.with_permit(kind, item),
                _ => item,
            }
        });
        blocks.push(Block::List {
            label: line(self.say_text(Text::CheckTitle)),
            items: items.collect(),
        });
    }

    /// Says what is wrong with the extension, and offers what helps. Only one thing at a time
    /// is wrong with it, so there is only one entry.
    fn with_remedy(&self, item: Item) -> Item {
        let Some(problem) = self.extension_problem() else {
            let works = self.extension.is_some() && self.is_deaf() && self.link == Link::Up;
            return Item {
                // The background service has not noticed yet.
                buttons: works
                    .then(|| button(self.say_text(Text::FixRestart), Action::RestartService))
                    .into_iter()
                    .collect(),
                ..item
            };
        };
        self.with_problem(&problem, item)
    }

    /// Explains a finding of the check like any other problem.
    pub(crate) fn with_problem(&self, problem: &Problem, item: Item) -> Item {
        let Block::Problem {
            what,
            why,
            fix,
            buttons,
            ..
        } = self.problem_block(problem)
        else {
            return item;
        };
        Item {
            title: what,
            lines: vec![why, fix],
            buttons,
            ..item
        }
    }

    /// Whether devices in other networks can find this one, if that is no problem.
    fn lookup(&self) -> Text {
        let diagnosis = self.diagnosis.as_ref();
        match diagnosis.map(|diagnosis| (diagnosis.dns, diagnosis.dns_reached)) {
            Some((false, _)) => Text::CheckLookupOff,
            Some((true, Some(true))) => Text::CheckLookupGood,
            // It takes a moment after the start.
            _ => Text::CheckLookupUnknown,
        }
    }

    /// Whether a device cannot connect because of its version.
    fn has_other_versions(&self) -> bool {
        let mut devices = self.devices.iter();
        devices.any(|device| device.version_gap.is_some())
    }

    /// What helps if the background service has another version.
    fn other_version(&self, blocks: &mut Vec<Block>) {
        let (text, action) = match self.owner() {
            _ if self.starts_other_copy() => return self.offer_replacing(blocks),
            Owner::System | Owner::Interface => (Text::FixRestart, Action::RestartService),
            Owner::Other => return,
        };
        blocks.push(Block::Buttons {
            buttons: vec![main_button(self.say_text(text), action)],
        });
    }

    /// The button for using this app instead of another copy, or why there is none.
    fn offer_replacing(&self, blocks: &mut Vec<Block>) {
        if !self.can_replace() {
            blocks.push(hint(self.say_text(Text::SettingsLoginPlace)));
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![button(self.say_text(Text::FixReplace), Action::AskReplace)],
        });
    }

    fn can_replace(&self) -> bool {
        self.around.lasting && self.starts_other_copy()
    }

    fn finding(&self, kind: &str, is_good: bool) -> Text {
        let is_alone = self
            .status
            .as_ref()
            .is_some_and(|status| status.members <= 1);
        let is_running = self.link == Link::Up;
        let (good, bad) = match kind {
            "version" if self.starts_other_copy() => {
                (Text::CheckVersionGood, Text::CheckVersionCopy)
            }
            "version" if self.owner() == Owner::Other => {
                (Text::CheckVersionGood, Text::CheckVersionManual)
            }
            "version" => (Text::CheckVersionGood, Text::CheckVersionBad),
            "daemon" if is_running => (Text::CheckServiceGood, Text::CheckServiceManual),
            "daemon" => (Text::CheckServiceGood, Text::CheckServiceBad),
            "key" => (Text::CheckKeyGood, Text::CheckKeyBad),
            "control" => (Text::CheckControlGood, Text::CheckControlBad),
            "settings" => (Text::CheckSettingsGood, Text::CheckSettingsBad),
            "clipboard" => (Text::CheckClipboardGood, Text::CheckClipboardBad),
            "extension" => (Text::CheckExtensionGood, Text::CheckExtensionBad),
            "sync" => (Text::CheckSyncGood, Text::CheckSyncBad),
            "network" => (Text::CheckNetworkGood, Text::CheckNetworkBad),
            "dns" => (self.lookup(), Text::CheckLookupBad),
            "members" if is_alone => (Text::StateAlone, Text::StateAlone),
            "members" if self.has_other_versions() => {
                (Text::CheckDeviceGood, Text::CheckDeviceVersion)
            }
            "members" => (Text::CheckDeviceGood, Text::CheckDeviceBad),
            "local_network" => (Text::CheckNearbyGood, Text::CheckNearbyBad),
            "discovery" => (Text::CheckSearchGood, Text::CheckSearchBad),
            "background" => (Text::CheckBackgroundGood, Text::CheckBackgroundBad),
            // Nobody can find out how it is set, so there is only what to do.
            "asus" => (Text::CheckAsus, Text::CheckAsus),
            "notifications" => (Text::CheckNoticesGood, Text::CheckNoticesBad),
            "camera" => (Text::CheckCameraGood, Text::CheckCameraBad),
            "firewall" => (Text::CheckFirewallGood, Text::CheckFirewallBad),
            "clock" => (Text::CheckClockGood, Text::CheckClockBad),
            _ => (Text::CheckOtherGood, Text::CheckOtherBad),
        };
        if is_good { good } else { bad }
    }

    /// The version, and whether there is a newer one.
    fn version(&self, now: Duration, blocks: &mut Vec<Block>) {
        let version = [("version", self.around.version.as_str())];
        blocks.push(text(self.words().fill(Text::SettingsVersion, &version)));
        let asked = self.around.updates.asked;
        let known = match (self.newer_version(), self.around.updates.newest, asked) {
            (Some(newer), ..) => {
                let version = [("version", &*newer.to_string())];
                self.words().fill(Text::UpdateNew, &version)
            }
            (None, Some(_), Some(asked)) => {
                let time = [("time", &*self.ago(asked, now))];
                self.words().fill(Text::UpdateNone, &time)
            }
            _ => self.say_text(Text::UpdateUnknown).to_owned(),
        };
        blocks.push(hint(known));
        match self.searching {
            Some(Search::Running { .. }) => {
                blocks.push(Block::Working {
                    text: line(self.say_text(Text::UpdateSearching)),
                });
                return;
            }
            Some(Search::TooSoon) => blocks.push(Block::Message {
                text: line(self.say_text(Text::UpdateTooSoon)),
            }),
            Some(Search::Failed(trouble)) => blocks.push(self.problem_block(&trouble.into())),
            None => {}
        }
        let mut buttons = vec![button(
            self.say_text(Text::UpdateCheck),
            Action::CheckUpdate,
        )];
        if self.newer_version().is_some() {
            buttons.push(button(self.say_text(Text::Download), Action::Download));
        }
        blocks.push(Block::Buttons { buttons });
    }

    fn settings(&self, now: Duration, is_busy: bool, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::TabSettings)));
        if is_busy {
            return;
        }
        let settings = &self.settings;
        let switch = |label, hint, on, action| Block::Switch {
            label: line(self.say_text(label)),
            hint: Some(line(self.say_text(hint))),
            on,
            fixed: false,
            action,
        };
        let languages = [
            (None, Text::LanguageSystem),
            (Some(Language::English), Text::LanguageEnglish),
            (Some(Language::Chinese), Text::LanguageChinese),
        ];
        let languages = languages.map(|(language, text)| {
            let action = Action::SetLanguage(language);
            choice(self.say_text(text), action, language == settings.language)
        });
        blocks.push(Block::Choice {
            label: line(self.say_text(Text::SettingsLanguage)),
            options: languages.into(),
        });
        let starts_at_login = self.seen.installed == Some(true);
        if self.is_phone() {
            blocks.push(switch(
                Text::SettingsKeep,
                Text::SettingsKeepHint,
                settings.keep_connected,
                Action::SetKeep(!settings.keep_connected),
            ));
            if let Some(trouble) = self.missing(Permit::Notifications)
                && settings.keep_connected
            {
                blocks.push(self.problem_block(&trouble.into()));
            }
            blocks.push(switch(
                Text::SettingsSendOnOpen,
                Text::SettingsSendOnOpenHint,
                settings.send_on_open,
                Action::SetSendOnOpen(!settings.send_on_open),
            ));
        } else if self.starts_other_copy() {
            blocks.push(hint(self.say_text(Text::SettingsLoginOther)));
            self.offer_replacing(blocks);
        } else {
            blocks.push(switch(
                Text::LoginSwitch,
                Text::SettingsLoginHint,
                starts_at_login,
                Action::SetLogin(!starts_at_login),
            ));
        }
        blocks.push(switch(
            Text::SettingsHide,
            Text::SettingsHideHint,
            settings.hide_previews,
            Action::SetHide(!settings.hide_previews),
        ));
        // Whoever only wants the local network does not want this either.
        blocks.push(Block::Switch {
            label: line(self.say_text(Text::SettingsUpdates)),
            hint: Some(line(self.say_text(match settings.local_only {
                true => Text::SettingsUpdatesLocal,
                false => Text::SettingsUpdatesHint,
            }))),
            on: settings.check_updates && !settings.local_only,
            fixed: settings.local_only,
            action: Action::SetCheckUpdates(!settings.check_updates),
        });
        blocks.push(switch(
            Text::SettingsNotify,
            Text::SettingsNotifyHint,
            settings.notify,
            Action::SetNotify(!settings.notify),
        ));
        blocks.push(switch(
            Text::SettingsImages,
            Text::SettingsImagesHint,
            settings.images,
            Action::SetImages(!settings.images),
        ));
        if self.is_phone() && settings.images {
            blocks.push(switch(
                Text::SettingsMetered,
                Text::SettingsMeteredHint,
                settings.fetch_on_metered,
                Action::SetFetchOnMetered(!settings.fetch_on_metered),
            ));
            let ways = [
                (LargeImages::Ask, Text::LargeAsk),
                (LargeImages::Shrink, Text::LargeShrink),
                (LargeImages::Refuse, Text::LargeRefuse),
            ];
            let ways = ways.map(|(way, text)| {
                let action = Action::SetLargeImages(way);
                choice(self.say_text(text), action, way == settings.large_images)
            });
            blocks.push(Block::Choice {
                label: line(self.say_text(Text::SettingsLarge)),
                options: ways.into(),
            });
        }
        let directions = [
            (Direction::Both, Text::DirectionBoth),
            (Direction::SendOnly, Text::DirectionSend),
            (Direction::ReceiveOnly, Text::DirectionReceive),
        ];
        let directions = directions.map(|(direction, text)| {
            let action = Action::SetDirection(direction);
            choice(self.say_text(text), action, direction == settings.direction)
        });
        blocks.push(Block::Choice {
            label: line(self.say_text(Text::SettingsDirection)),
            options: directions.into(),
        });
        blocks.push(switch(
            Text::SettingsLocal,
            Text::SettingsLocalHint,
            settings.local_only,
            Action::SetLocalOnly(!settings.local_only),
        ));
        blocks.push(hint(self.say_text(Text::SettingsRestart)));
        blocks.push(heading(self.say_text(Text::StartOver)));
        blocks.push(hint(self.say_text(Text::StartOverHint)));
        blocks.push(Block::Buttons {
            buttons: vec![danger(self.say_text(Text::StartOver), Action::AskStartOver)],
        });
        blocks.push(heading(self.say_text(Text::SettingsAbout)));
        self.version(now, blocks);
        if self.is_phone() {
            return;
        }
        // Not every desktop shows the icon with its menu.
        blocks.push(Block::Buttons {
            buttons: vec![button(self.say_text(Text::TrayQuit), Action::AskQuit)],
        });
    }

    fn clearing(&self, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::ClearTitle)));
        for about in [
            Text::ClearWhat,
            Text::ClearLater,
            Text::ClearNot,
            Text::ClearFinal,
        ] {
            blocks.push(text(self.say_text(about)));
        }
        if self.aftermath(Duration::MAX, blocks) {
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                danger(self.say_text(Text::ClearAll), Action::Clear),
            ],
        });
    }

    fn starting_over(&self, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::StartOverTitle)));
        blocks.push(text(self.say_text(Text::StartOverWhat)));
        let status = self.status.as_ref();
        // The others do not list a computer that they have removed.
        if let Some(status) = status.filter(|status| status.group == GroupReport::Member) {
            blocks.push(text(self.old_entry(status)));
        }
        blocks.push(text(self.say_text(Text::StartOverFinal)));
        if self.aftermath(Duration::MAX, blocks) {
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                danger(self.say_text(Text::StartOver), Action::StartOver),
            ],
        });
    }

    /// What the system may ask when the background service starts for the first time.
    fn questions(&self) -> Text {
        match self.around.platform {
            Platform::Mac => Text::QuestionsMac,
            Platform::Windows => Text::QuestionsWindows,
            Platform::Linux => Text::QuestionsLinux,
            Platform::Android => Text::QuestionsAndroid,
        }
    }

    fn replacing(&self, now: Duration, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::ReplaceTitle)));
        for what in [Text::ReplaceWhat, Text::ReplaceKeeps, Text::ReplaceOther] {
            blocks.push(text(self.say_text(what)));
        }
        if let Some(program) = &self.seen.program {
            let program = [("program", program.as_str())];
            blocks.push(hint(self.words().fill(Text::ReplaceWhere, &program)));
        }
        // To the system, this is another program.
        blocks.push(heading(self.say_text(Text::WelcomeQuestions)));
        blocks.push(text(self.say_text(self.questions())));
        if self.aftermath(now, blocks) {
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                main_button(self.say_text(Text::FixReplace), Action::Replace),
            ],
        });
    }

    /// A page that asks whether to do something. The first text is the title.
    fn question<const N: usize>(
        &self,
        texts: [Text; N],
        (label, action): (Text, Action),
        now: Duration,
        blocks: &mut Vec<Block>,
    ) {
        for (index, what) in texts.into_iter().enumerate() {
            let block = if index == 0 { title } else { text };
            blocks.push(block(self.say_text(what)));
        }
        if self.aftermath(now, blocks) {
            return;
        }
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                main_button(self.say_text(label), action),
            ],
        });
    }

    fn removing_extension(&self, now: Duration, blocks: &mut Vec<Block>) {
        let texts = [
            Text::RemoveExtensionTitle,
            Text::RemoveExtensionKeeps,
            Text::RemoveExtensionThen,
        ];
        let main = (Text::FixRemoveExtension, Action::RemoveExtension);
        self.question(texts, main, now, blocks);
        // What exactly goes away comes first.
        if let Some(Extension::Covered { path, .. }) = &self.extension {
            let path = [("path", path.as_str())];
            let what = self.words().fill(Text::RemoveExtensionWhat, &path);
            blocks.insert(1, text(what));
        }
    }

    fn quitting(&self, blocks: &mut Vec<Block>) {
        blocks.push(title(self.say_text(Text::QuitTitle)));
        let what = match self.owner() {
            Owner::Interface => Text::QuitOwn,
            Owner::System | Owner::Other => Text::QuitService,
        };
        blocks.push(text(self.say_text(what)));
        blocks.push(Block::Buttons {
            buttons: vec![
                button(self.say_text(Text::Cancel), Action::Dismiss),
                main_button(self.say_text(Text::QuitConfirm), Action::Quit),
            ],
        });
    }

    fn setup(&self, step: Step, now: Duration, blocks: &mut Vec<Block>) {
        if step == Step::Welcome {
            blocks.extend(self.image_block());
        }
        let head = match step {
            Step::Welcome => Text::WelcomeTitle,
            Step::Name => Text::NameTitle,
            Step::Kind => Text::KindTitle,
            Step::Join => Text::JoinTitle,
            Step::Login => Text::LoginTitle,
            Step::Extension => Text::ExtensionTitle,
            Step::Done => Text::DoneTitle,
        };
        blocks.push(title(self.say_text(head)));
        self.about_sending(blocks);
        let back = |step| button(self.say_text(Text::Back), Action::Setup(step));
        let main = |text, action| main_button(self.say_text(text), action);
        // Without a connection, nothing of this works.
        if let Link::Down(problem) = &self.link {
            blocks.push(self.problem_block(problem));
        }
        if self.aftermath(now, blocks) {
            return;
        }
        let buttons = match step {
            Step::Welcome => {
                blocks.push(text(self.say_text(Text::WelcomeWhat)));
                blocks.push(text(self.say_text(Text::WelcomePrivacy)));
                blocks.push(text(self.say_text(Text::WelcomeUpdates)));
                blocks.push(heading(self.say_text(Text::WelcomeQuestions)));
                blocks.push(text(self.say_text(self.questions())));
                vec![main(Text::WelcomeBegin, Action::Setup(Step::Name))]
            }
            Step::Name => {
                blocks.push(Block::Field {
                    id: NAME,
                    label: line(self.say_text(Text::NameLabel)),
                    value: line(&self.name),
                    digits: false,
                    submit: Some(Action::TakeName),
                    change: None,
                });
                blocks.push(hint(self.say_text(Text::NameHint)));
                vec![back(Step::Welcome), main(Text::Next, Action::TakeName)]
            }
            // Whoever is fast has to wait for the background service.
            Step::Kind if self.link == Link::Starting => {
                blocks.push(text(self.say_text(Text::StateStarting)));
                vec![back(Step::Name)]
            }
            Step::Kind => {
                blocks.push(text(self.say_text(Text::KindHint)));
                blocks.push(hint(self.say_text(Text::KindLater)));
                let join = Action::Setup(Step::Join);
                vec![
                    main(Text::KindFirst, Action::Found),
                    main(Text::KindJoin, join),
                    back(Step::Name),
                ]
            }
            Step::Join => {
                self.about_local_network(blocks);
                self.scanning(blocks);
                blocks.push(text(self.say_text(Text::JoinHow)));
                self.joining(Some(Action::Join), blocks);
                vec![back(Step::Kind), main(Text::JoinStart, Action::Join)]
            }
            Step::Login => {
                blocks.push(text(self.say_text(Text::LoginWhat)));
                blocks.push(Block::Switch {
                    label: line(self.say_text(Text::LoginSwitch)),
                    hint: None,
                    on: self.plan_login,
                    fixed: false,
                    action: Action::PlanLogin(!self.plan_login),
                });
                vec![main(Text::Next, Action::TakeLogin)]
            }
            Step::Extension => {
                blocks.push(text(self.say_text(Text::ExtensionWhat)));
                // Something that has just failed is enough at a time.
                if let Some(problem) = self.extension_problem().filter(|_| self.problem.is_none()) {
                    blocks.push(self.problem_block(&problem));
                }
                vec![button(
                    self.say_text(Text::AddLater),
                    Action::Setup(Step::Done),
                )]
            }
            Step::Done => {
                self.how_things_are_now(now, blocks);
                blocks.push(text(self.say_text(match self.around.platform {
                    Platform::Mac => Text::DoneMac,
                    Platform::Windows => Text::DoneWindows,
                    Platform::Linux => Text::DoneLinux,
                    Platform::Android => Text::DoneAndroid,
                })));
                vec![main(Text::DoneStart, Action::Finish)]
            }
        };
        blocks.push(Block::Buttons { buttons });
    }

    /// Only the sentence, without buttons.
    fn how_things_are_now(&self, now: Duration, blocks: &mut Vec<Block>) {
        let sentence = self.sentence(now);
        blocks.push(Block::State {
            mood: sentence.mood,
            text: line(sentence.text),
            hint: sentence.hint.map(|hint| line(self.say_text(hint))),
        });
    }

    /// The fields for a code and an id. `submit` is what Return does in them.
    fn joining(&self, submit: Option<Action>, blocks: &mut Vec<Block>) {
        blocks.push(Block::Field {
            id: CODE,
            label: line(self.say_text(Text::CodeLabel)),
            value: Line::default(),
            digits: true,
            submit: submit.clone(),
            change: None,
        });
        blocks.push(Block::Switch {
            label: line(self.say_text(Text::JoinOther)),
            hint: None,
            on: self.in_other_network,
            fixed: false,
            action: Action::OtherNetwork(!self.in_other_network),
        });
        if self.in_other_network {
            blocks.push(text(self.say_text(Text::JoinOtherHow)));
            blocks.push(Block::Field {
                id: ID,
                label: line(self.say_text(Text::IdLabel)),
                value: line(&self.other_id),
                digits: false,
                submit,
                change: None,
            });
        }
    }
}

/// Adds what the background service says.
fn with_details(problem: Problem, more: &str) -> Problem {
    let details = problem.details.iter().map(String::as_str);
    let details: Vec<_> = details.chain([more]).collect();
    Problem {
        details: Some(details.join("\n")),
        ..problem
    }
}

/// Whether a directly connected device is in the same network. An address of IPv6 can look
/// the same in both cases, and so can those of private networks across the internet.
fn where_is(remote: &str) -> Text {
    let Ok(address) = remote.parse::<SocketAddr>() else {
        return Text::DeviceDirect;
    };
    match address.ip().to_canonical() {
        IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() || ip.is_loopback() => {
            Text::DeviceNear
        }
        // Shared by carriers and some private networks.
        IpAddr::V4(ip) if ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64 => {
            Text::DeviceDirect
        }
        IpAddr::V4(_) => Text::DeviceFar,
        IpAddr::V6(ip)
            if ip.is_unicast_link_local() || ip.is_unique_local() || ip.is_loopback() =>
        {
            Text::DeviceNear
        }
        IpAddr::V6(_) => Text::DeviceDirect,
    }
}
