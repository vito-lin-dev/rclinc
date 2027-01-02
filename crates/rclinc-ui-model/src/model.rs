//! What is known, and what follows from what happens.

mod extension;
mod moving;
mod scanning;

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use rclinc_client::{
    Diagnosis, GroupReport, HistoryReport, ImageState, JoinProblem, LoggedEvent, PairingReport,
    PeerReport, Request, Response, StatusReport, Topic,
};
use rclinc_core::{
    ClipText, Command, DeviceId, DeviceName, HashPrefix, ImageData, Invitation, Limiter,
    PAIRING_WINDOW, PairingCode, Pause, PeerAddr, Selection,
};

use crate::{
    effect::{
        Action, CheckReport, Effect, Extension, Failure, Fields, Input, Owner, Page, Platform,
        Purpose, Seen, Step, Surroundings, Tab,
    },
    notes,
    phone::Phone,
    service::{Loss, Origin, Plan, Situation, decide},
    settings::{Change, Settings},
    text::{Language, Text, Trouble, Words},
    updates::Search,
};

pub(crate) use moving::{Moving, Stage};

/// How long a message about something that has worked stays.
const MESSAGE_TIME: Duration = Duration::from_secs(6);

/// The ids of the fields.
pub(crate) const NAME: &str = "name";
pub(crate) const CODE: &str = "code";
pub(crate) const ID: &str = "id";
pub(crate) const SEARCH: &str = "search";

/// The connection to the background service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Link {
    /// Not yet.
    Starting,
    /// There is one.
    Up,
    /// There was one a moment ago.
    Lost,
    /// There is none, and the user has to do something.
    Down(Problem),
}

/// Something that went wrong, with technical details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) trouble: Trouble,
    pub(crate) details: Option<String>,
}

impl From<Trouble> for Problem {
    fn from(trouble: Trouble) -> Self {
        Self {
            trouble,
            details: None,
        }
    }
}

/// A pairing code for another device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) code: PairingCode,
    /// When it expires.
    pub(crate) until: Duration,
    pub(crate) outcome: PairingReport,
    /// The same for a phone to scan, as soon as the addresses are known.
    pub(crate) invitation: Option<Invitation>,
}

/// The state of the interface. Times are given as the time since 1970.
#[derive(Debug, Clone)]
pub struct Model {
    pub(crate) around: Surroundings,
    pub(crate) settings: Settings,
    /// Why the settings could not be read.
    pub(crate) unreadable: Option<String>,

    pub(crate) link: Link,
    pub(crate) seen: Seen,
    /// See [`Situation`].
    was_connected: bool,
    started: bool,
    since: Option<Duration>,
    /// Whether a setting has changed while the background service was starting, which may
    /// have read the one before.
    has_new_settings: bool,

    pub(crate) status: Option<StatusReport>,
    /// All devices, including this one.
    pub(crate) devices: Vec<PeerReport>,
    pub(crate) copies: Vec<HistoryReport>,
    /// Oldest first.
    pub(crate) events: Vec<LoggedEvent>,
    pub(crate) diagnosis: Option<Diagnosis>,
    /// How things are with the extension for GNOME, if this computer needs it.
    pub(crate) extension: Option<Extension>,
    /// What the user lets a phone do.
    pub(crate) phone: Phone,

    pub(crate) page: Page,
    /// The pages to return to from questions, the last one first. One can come during another.
    behind: Vec<Page>,
    /// Whether the first setup is not over yet.
    pub(crate) in_setup: bool,
    /// What the user waits for.
    pub(crate) busy: Option<Text>,
    pub(crate) problem: Option<Problem>,
    message: Option<(String, Duration)>,

    pub(crate) name: String,
    pub(crate) other_id: String,
    pub(crate) in_other_network: bool,
    pub(crate) plan_login: bool,
    joining: Option<Request>,
    /// How far connecting this computer to other devices than before has come.
    pub(crate) moving: Option<Moving>,
    pub(crate) offer: Option<Offer>,
    /// What was scanned, until the user has decided about it.
    pub(crate) invitation: Option<Invitation>,
    /// The user has pressed the button for scanning, and the system may ask something first.
    pub(crate) wants_camera: bool,
    /// The user wanted to send something before this device was set up.
    pub(crate) was_sending: bool,
    pub(crate) search: String,
    /// Hidden texts the user wanted to see, by the beginning of their hash.
    pub(crate) revealed: BTreeMap<String, ClipText>,
    /// The same for images.
    revealed_images: BTreeSet<String>,
    /// Small pictures of the images among the recent copies, or that there is none.
    thumbnails: BTreeMap<String, Option<ImageData>>,
    /// The one that the background service is making now.
    awaited: Option<String>,
    /// Whether the last thing that the user wanted to copy again was an image.
    chose_image: bool,
    /// The image that is fetched for the user.
    fetching: Option<String>,
    is_open: bool,
    pub(crate) report: Option<CheckReport>,
    /// The last search for a new version, as far as it matters to the user.
    pub(crate) searching: Option<Search>,

    /// The number of the next event that may need a notification.
    pub(crate) next_event: u64,
    limiter: Limiter<Duration>,
    /// Whether notifications of the interface reach nobody.
    is_mute: bool,
}

impl Model {
    /// The state at the start, and what to do first. `settings` comes with an explanation
    /// if they could not be read.
    pub fn start(around: Surroundings, settings: Result<Settings, String>) -> (Self, Vec<Effect>) {
        let (settings, unreadable) = match settings {
            Ok(settings) => (settings, None),
            Err(reason) => (Settings::default(), Some(reason)),
        };
        let is_new = around.is_new;
        let model = Self {
            name: around.computer.clone(),
            plan_login: around.lasting,
            is_open: around.is_open,
            around,
            settings,
            unreadable,
            link: Link::Starting,
            seen: Seen::default(),
            was_connected: false,
            started: false,
            since: None,
            has_new_settings: false,
            status: None,
            devices: Vec::new(),
            copies: Vec::new(),
            events: Vec::new(),
            diagnosis: None,
            extension: None,
            phone: Phone::default(),
            page: match is_new {
                true => Page::Setup(Step::Welcome),
                false => Page::Tab(Tab::Recent),
            },
            behind: Vec::new(),
            in_setup: is_new,
            busy: None,
            problem: None,
            message: None,
            other_id: String::new(),
            in_other_network: false,
            joining: None,
            moving: None,
            offer: None,
            invitation: None,
            wants_camera: false,
            was_sending: false,
            search: String::new(),
            revealed: BTreeMap::new(),
            revealed_images: BTreeSet::new(),
            thumbnails: BTreeMap::new(),
            awaited: None,
            chose_image: false,
            fetching: None,
            report: None,
            searching: None,
            next_event: 0,
            limiter: Limiter::default(),
            is_mute: false,
        };
        (model, vec![Effect::Connect { later: false }])
    }

    /// The language of the interface.
    pub fn language(&self) -> Language {
        self.settings.language.unwrap_or(self.around.language)
    }

    /// The words for this kind of device in that language.
    pub(crate) fn words(&self) -> Words {
        Words {
            language: self.language(),
            on_phone: self.is_phone(),
        }
    }

    /// Whether this is a phone or a tablet. There, the background service is a part of the app,
    /// nobody logs in, and there is no icon with a menu.
    pub(crate) fn is_phone(&self) -> bool {
        self.around.platform == Platform::Android
    }

    /// What is in the window.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Who keeps the background service running.
    pub(crate) fn owner(&self) -> Owner {
        match self.seen {
            Seen { own: true, .. } => Owner::Interface,
            Seen {
                installed: Some(true),
                ..
            } => Owner::System,
            _ => Owner::Other,
        }
    }

    /// Whether the background service is another program than that of this app, if that is
    /// known.
    pub(crate) fn is_other_copy(&self) -> Option<bool> {
        let running = self.diagnosis.as_ref()?.program.as_ref()?;
        Some(running != self.around.program.as_ref()?)
    }

    /// Whether another copy than that of this app starts at login.
    pub(crate) fn starts_other_copy(&self) -> bool {
        if self.seen.installed != Some(true) {
            return false;
        }
        match &self.seen.program {
            Some(program) => Some(program) != self.around.program.as_ref(),
            // This app writes settings that it can read, so somebody else has written them.
            None => self.is_other_copy() != Some(false),
        }
    }

    /// Where the background service comes from, without asking it.
    fn origin(&self) -> Origin {
        match self.owner() {
            Owner::System if self.starts_other_copy() => Origin::Other,
            Owner::System | Owner::Interface => Origin::Own,
            Owner::Other => Origin::Unknown,
        }
    }

    pub(crate) fn message(&self, now: Duration) -> Option<&str> {
        let message = self.message.as_ref();
        message
            .filter(|(_, until)| now < *until)
            .map(|(text, _)| text.as_str())
    }

    pub(crate) fn say(&mut self, text: String, now: Duration) {
        self.message = Some((text, now + MESSAGE_TIME));
    }

    fn fail(&mut self, trouble: Trouble, details: impl Into<String>) {
        self.busy = None;
        self.problem = Some(Problem {
            trouble,
            details: Some(details.into()),
        });
    }

    /// Takes note of what has happened and says what to do.
    pub fn handle(&mut self, input: Input, now: Duration) -> Vec<Effect> {
        let mut effects = self.follow(input, now);
        self.forget_moving();
        for effect in &effects {
            match effect {
                Effect::ShowWindow => self.is_open = true,
                Effect::HideWindow => self.is_open = false,
                _ => {}
            }
        }
        effects.extend(self.ask_thumbnail());
        effects
    }

    /// Whether nothing speaks against showing the image.
    pub(crate) fn may_show(&self, hash: &str) -> bool {
        !self.settings.hide_previews || self.revealed_images.contains(hash)
    }

    /// What an image looks like, if that is known and may be shown.
    pub(crate) fn thumbnail(&self, hash: &str) -> Option<&ImageData> {
        let thumbnail = self.thumbnails.get(hash).filter(|_| self.may_show(hash));
        thumbnail.and_then(Option::as_ref)
    }

    /// Asks for the next picture that is missing on the page. One after the other, because
    /// making one takes a moment.
    fn ask_thumbnail(&mut self) -> Option<Effect> {
        let is_visible = self.is_open && self.page == Page::Tab(Tab::Recent);
        if !is_visible || self.link != Link::Up || self.awaited.is_some() {
            return None;
        }
        let missing = self.copies.iter().find(|copy| {
            is_here(copy) && self.may_show(&copy.hash) && !self.thumbnails.contains_key(&copy.hash)
        });
        let hash = missing?.hash.clone();
        let selection = Selection::Hash(hash.parse().ok()?);
        self.awaited = Some(hash.clone());
        let purpose = Purpose::Thumbnail(hash);
        Some(Effect::Ask(purpose, Request::Thumbnail(selection)))
    }

    /// Takes new entries, and looks what has become of the image that the user wants.
    fn take_copies(&mut self, copies: Vec<HistoryReport>, now: Duration) {
        self.copies = copies;
        let copies = &self.copies;
        self.thumbnails.retain(|hash, thumbnail| {
            let copy = copies.iter().find(|copy| copy.hash == *hash);
            copy.is_some_and(|copy| thumbnail.is_some() || is_here(copy))
        });
        let Some(hash) = self.fetching.take() else {
            return;
        };
        let copy = self.copies.iter().find(|copy| copy.hash == hash);
        match copy.and_then(|copy| copy.image).map(|image| image.state) {
            Some(ImageState::Here) => {
                self.say(self.words().text(Text::EntryCopied).to_owned(), now);
            }
            Some(ImageState::Fetching { .. }) => self.fetching = Some(hash),
            Some(ImageState::Available | ImageState::Unavailable) => {
                self.problem = Some(Trouble::ImageGone.into());
            }
            // Somebody has cleared everything.
            None => {}
        }
    }

    /// Hides again what was only shown on request.
    fn hide_revealed(&mut self) {
        self.revealed.clear();
        self.revealed_images.clear();
        if self.settings.hide_previews {
            self.thumbnails.clear();
        }
    }

    fn follow(&mut self, input: Input, now: Duration) -> Vec<Effect> {
        match input {
            Input::Act(action, fields) => self.act(action, &fields, now),
            Input::Closed => self.close(),
            Input::Visited => vec![Effect::ShowWindow],
            Input::Connected { events, seen } => {
                self.link = Link::Up;
                self.around.is_new = false;
                self.seen = seen;
                (self.was_connected, self.started, self.since) = (true, false, None);
                (self.next_event, self.is_mute) = (events, false);
                (self.awaited, self.fetching) = (None, None);
                self.thumbnails.retain(|_, thumbnail| thumbnail.is_some());
                if std::mem::take(&mut self.has_new_settings) {
                    return self.restart(now);
                }
                let join = self.join_after_start(now);
                [
                    Topic::Devices,
                    Topic::History,
                    Topic::Events,
                    Topic::Pairing,
                ]
                .into_iter()
                .flat_map(|topic| self.refresh(topic))
                .chain([Effect::Ask(Purpose::Program, Request::Diagnose)])
                .chain(self.look_at_extension())
                .chain(join)
                .collect()
            }
            Input::NoConnection(loss, seen) => self.reconnect(loss, seen, now),
            Input::Changed(topic) => self.refresh(topic),
            Input::Answered(purpose, Ok(response)) => self.accept(purpose, response, now),
            Input::Answered(purpose, Err(reason)) => self.refuse(purpose, reason, now),
            Input::Started(result) => {
                let later = result.is_err();
                if let Err(Failure { trouble, details }) = result {
                    let details = Some(details);
                    self.link = Link::Down(Problem { trouble, details });
                }
                vec![Effect::Connect { later }]
            }
            Input::LoginChanged(result) => {
                self.busy = None;
                match result {
                    Ok(()) if self.page == Page::Setup(Step::Login) => {
                        self.page = self.last_step();
                    }
                    Ok(()) => {}
                    Err(Failure { trouble, details }) => self.fail(trouble, details),
                }
                vec![Effect::Connect { later: false }]
            }
            Input::Replaced(result) => {
                self.busy = None;
                self.expect_start(now);
                match result {
                    Ok(()) => {
                        if self.page == Page::Replacing {
                            self.go_back();
                        }
                        self.say(self.words().text(Text::ReplaceDone).to_owned(), now);
                    }
                    Err(Failure { trouble, details }) => self.fail(trouble, details),
                }
                vec![Effect::Connect { later: false }]
            }
            Input::Saved(change, result) => self.saved(change, result, now),
            Input::Checked(result) => {
                self.busy = None;
                match result {
                    Ok(report) => self.report = Some(report),
                    Err(reason) => self.fail(Trouble::CheckFailed, reason),
                }
                Vec::new()
            }
            Input::StartedOver(result) => {
                self.busy = None;
                if !self.has_left(&result, now) {
                    match result {
                        Ok(()) => self.forget_everything(),
                        Err(reason) => self.fail(Trouble::StartOverFailed, reason),
                    }
                }
                vec![Effect::Connect { later: false }]
            }
            input @ (Input::Extension(_)
            | Input::ExtensionRemoved(_)
            | Input::ExtensionEnabled(_)
            | Input::LogoutAsked(_)) => self.follow_extension(input, now),
            Input::Newest(newest) => self.take_newest(newest),
            Input::Phone(phone) => self.take_phone(phone),
            Input::Sent(outcome) => {
                self.has_sent(&outcome, now);
                Vec::new()
            }
            Input::Scanned(text) => {
                self.take_scanned(&text);
                Vec::new()
            }
            Input::NotScanned(reason) => {
                self.has_not_scanned(reason);
                Vec::new()
            }
            Input::NoBrowser(reason) => {
                self.fail(Trouble::NoBrowser, reason);
                Vec::new()
            }
            Input::NoteFailed { event } => {
                self.is_mute = true;
                vec![Effect::LetNotify { event }]
            }
            Input::Tick => {
                let mut effects = self.go_on_moving(now);
                effects.extend(self.look_for_update(now));
                let Some(count) = self.limiter.summary(now) else {
                    return effects;
                };
                let (title, body) = notes::summary(self.words(), count);
                let event = self
                    .next_event
                    .saturating_sub(u64::try_from(count).unwrap_or(0));
                effects.extend(self.notify(title, body, event));
                effects
            }
        }
    }

    /// What to ask when something has changed.
    fn refresh(&self, topic: Topic) -> Vec<Effect> {
        let requests = match topic {
            Topic::History => vec![Request::Status, self.ask_history()],
            Topic::Devices => vec![Request::Status, Request::Peers],
            Topic::Clipboard => {
                // What is wrong with it may be the extension.
                let mut effects = vec![
                    Effect::Ask(Purpose::Refresh, Request::Status),
                    Effect::Ask(Purpose::Program, Request::Diagnose),
                ];
                effects.extend(self.look_at_extension());
                return effects;
            }
            Topic::Sync => vec![Request::Status],
            Topic::Events => vec![Request::Events],
            Topic::Pairing if self.offer.is_some() => {
                return vec![Effect::Ask(Purpose::CodeState, Request::PairStatus)];
            }
            Topic::Pairing => Vec::new(),
        };
        let requests = requests.into_iter();
        requests
            .map(|request| Effect::Ask(Purpose::Refresh, request))
            .collect()
    }

    /// Without texts if they are to be hidden, so that they do not even come here.
    fn ask_history(&self) -> Request {
        Request::History {
            show: !self.settings.hide_previews,
        }
    }

    fn reconnect(&mut self, loss: Loss, seen: Seen, now: Duration) -> Vec<Effect> {
        self.seen = seen;
        if self.link == Link::Up {
            self.link = Link::Lost;
            self.since = None;
        }
        if self.around.is_new && loss == Loss::NotRunning {
            // Nothing starts before the user has read the first page.
            return vec![Effect::Connect { later: true }];
        }
        let since = *self.since.get_or_insert(now);
        let situation = Situation {
            loss,
            installed: self.seen.installed,
            origin: self.origin(),
            lasting: self.around.lasting,
            was_connected: self.was_connected,
            started: self.started,
            waited: now.saturating_sub(since),
        };
        let owner = match decide(&situation) {
            Plan::StartService => Owner::System,
            Plan::StartOwn => Owner::Interface,
            Plan::Wait => return vec![Effect::Connect { later: true }],
            Plan::Tell(trouble) => {
                let details = match situation.loss {
                    Loss::Other(reason) => Some(reason),
                    _ => None,
                };
                // Whoever tried to start it knows more.
                let knows_more =
                    matches!(&self.link, Link::Down(problem) if problem.details.is_some());
                if !(knows_more && trouble == Trouble::ServiceFailed) {
                    self.link = Link::Down(Problem { trouble, details });
                }
                return vec![Effect::Connect { later: true }];
            }
        };
        self.expect_start(now);
        vec![Effect::Start(owner)]
    }

    /// From now on, there will be no connection for a moment, and that is fine.
    fn expect_start(&mut self, now: Duration) {
        self.link = Link::Starting;
        (self.was_connected, self.started, self.since) = (false, true, Some(now));
    }

    fn saved(
        &mut self,
        change: Change,
        result: Result<Settings, String>,
        now: Duration,
    ) -> Vec<Effect> {
        match result {
            Err(reason) => {
                self.fail(Trouble::SettingsNotSaved, reason);
                return Vec::new();
            }
            Ok(settings) => self.settings = settings,
        }
        self.unreadable = None;
        if let Change::HidePreviews(_) = change {
            self.copies.iter_mut().for_each(|copy| copy.text = None);
            self.hide_revealed();
            return vec![Effect::Ask(Purpose::Refresh, self.ask_history())];
        }
        if !change.needs_restart() {
            return Vec::new();
        }
        if self.link != Link::Up {
            self.has_new_settings = true;
            return Vec::new();
        }
        self.restart(now)
    }

    fn restart(&mut self, now: Duration) -> Vec<Effect> {
        match self.owner() {
            Owner::Other => {
                self.problem = Some(Trouble::ServiceForeign.into());
                Vec::new()
            }
            owner => {
                self.expect_start(now);
                vec![Effect::Restart(owner)]
            }
        }
    }

    /// After starting over, this is a new device.
    fn forget_everything(&mut self) {
        self.forget_devices();
        self.joining = None;
        self.name = self.around.computer.clone();
        self.page = Page::Tab(Tab::Recent);
        self.behind.clear();
    }

    /// Whatever the background service said before starting over is no longer right.
    fn forget_devices(&mut self) {
        self.status = None;
        self.devices.clear();
        self.copies.clear();
        self.events.clear();
        self.revealed.clear();
        self.revealed_images.clear();
        self.thumbnails.clear();
        self.fetching = None;
        self.diagnosis = None;
        self.report = None;
        self.offer = None;
    }

    /// Takes the answer to a request.
    fn accept(&mut self, purpose: Purpose, response: Response, now: Duration) -> Vec<Effect> {
        match (purpose, response) {
            (Purpose::Refresh, Response::Status(status)) => return self.take_status(*status, now),
            (Purpose::Refresh, Response::Peers(devices)) => self.devices = devices,
            (Purpose::Refresh, Response::History(copies)) => {
                // The settings may have changed in between.
                if !self.settings.hide_previews || copies.iter().all(|copy| copy.text.is_none()) {
                    self.take_copies(copies, now);
                }
            }
            (Purpose::Refresh, Response::Events(events)) => return self.take_events(events, now),
            (Purpose::Program, Response::Diagnosis(diagnosis)) => {
                self.diagnosis = Some(*diagnosis);
            }
            (Purpose::Reveal(hash), Response::History(copies)) => {
                let copy = copies.into_iter().find(|copy| copy.hash == hash);
                if let Some(text) = copy.and_then(|copy| copy.text) {
                    self.revealed.insert(hash, text);
                } else {
                    self.problem = Some(Trouble::EntryGone.into());
                }
            }
            (Purpose::Thumbnail(hash), Response::Thumbnail(thumbnail))
                if self.awaited.as_ref() == Some(&hash) =>
            {
                self.awaited = None;
                if self.may_show(&hash) {
                    let thumbnail = thumbnail.map(|thumbnail| thumbnail.0);
                    self.thumbnails.insert(hash, thumbnail);
                }
            }
            (Purpose::Copy, Response::Fetching { hash, .. }) => {
                self.fetching = Some(hash);
                let text = self.words().text(Text::EntryComing);
                self.say(text.to_owned(), now);
            }
            (Purpose::Copy, _) => {
                let text = self.words().text(Text::EntryCopied);
                self.say(text.to_owned(), now);
            }
            (Purpose::Found, _) => {
                self.busy = None;
                return self.add();
            }
            (Purpose::Code, Response::PairingCode(code)) => {
                self.busy = None;
                self.offer = Some(Offer {
                    code,
                    until: now + PAIRING_WINDOW,
                    outcome: PairingReport::Waiting,
                    invitation: None,
                });
                return vec![Effect::Ask(Purpose::Addresses, Request::Addresses)];
            }
            (Purpose::Addresses, Response::Addresses { device, addresses }) => {
                if let Some(offer) = &mut self.offer {
                    let code = offer.code.clone();
                    offer.invitation = Some(Invitation::new(device, code, &addresses));
                }
            }
            (Purpose::CodeState, Response::Pairing(outcome)) => {
                if let Some(offer) = &mut self.offer {
                    offer.outcome = outcome;
                }
            }
            (Purpose::Join, _) if self.has_joined(now) => {}
            (Purpose::Join, _) => {
                self.busy = None;
                self.joining = None;
                self.page = self.after_devices();
            }
            (Purpose::JoinProblem, Response::JoinProblem(problem))
                if self.explain_failure(problem, now) => {}
            (Purpose::JoinProblem, Response::JoinProblem(problem)) => {
                let trouble = problem.map_or(Trouble::RequestFailed, join_trouble);
                if let Some(problem) = &mut self.problem {
                    problem.trouble = trouble;
                }
            }
            (Purpose::Remove(device), _) => {
                self.busy = None;
                let name = self.name_of(device).unwrap_or_else(|| device.short());
                let text = self.words().fill(Text::RemoveDone, &[("name", &name)]);
                self.say(text, now);
                self.page = Page::Tab(Tab::Devices);
            }
            (Purpose::Clear, _) => {
                self.busy = None;
                if self.page == Page::Clearing {
                    self.go_back();
                }
                self.say(self.words().text(Text::ClearDone).to_owned(), now);
            }
            // Whatever has changed is announced as well.
            _ => {}
        }
        Vec::new()
    }

    /// Something that was asked did not work.
    fn refuse(&mut self, purpose: Purpose, reason: String, now: Duration) -> Vec<Effect> {
        match purpose {
            // The next change or the next connection asks again.
            Purpose::Refresh | Purpose::CodeState | Purpose::EndCode | Purpose::Program => {}
            // The six digits are enough.
            Purpose::Addresses => {}
            Purpose::JoinProblem => {
                self.explain_failure(None, now);
            }
            Purpose::Join => {
                if !self.note_failure(&reason) {
                    self.fail(Trouble::RequestFailed, reason);
                }
                return vec![Effect::Ask(Purpose::JoinProblem, Request::JoinProblem)];
            }
            Purpose::Thumbnail(hash) if self.awaited.as_ref() == Some(&hash) => {
                self.awaited = None;
                self.thumbnails.insert(hash, None);
            }
            Purpose::Thumbnail(_) => {}
            Purpose::Copy if self.chose_image => self.fail(Trouble::ImageGone, reason),
            Purpose::Copy | Purpose::Reveal(_) => self.fail(Trouble::EntryGone, reason),
            Purpose::Clear
            | Purpose::Pause
            | Purpose::Found
            | Purpose::Code
            | Purpose::Remove(_) => {
                self.fail(Trouble::RequestFailed, reason);
            }
        }
        Vec::new()
    }

    fn take_status(&mut self, status: StatusReport, now: Duration) -> Vec<Effect> {
        let is_new = status.group == GroupReport::None;
        self.status = Some(status);
        let is_waiting = self.busy.is_some();
        match self.page {
            Page::Setup(Step::Welcome | Step::Name | Step::Kind) if !is_new && !is_waiting => {
                // Somebody has set it up in another way.
                self.in_setup = false;
                self.page = Page::Tab(Tab::Recent);
            }
            Page::Tab(_) if is_new => {
                self.in_setup = true;
                self.page = Page::Setup(Step::Welcome);
            }
            _ => {}
        }
        self.go_on_moving(now)
    }

    fn take_events(&mut self, events: Vec<LoggedEvent>, now: Duration) -> Vec<Effect> {
        self.events = events;
        let own = self.status.as_ref().map(|status| status.id);
        let new: Vec<_> = self
            .events
            .iter()
            .filter(|event| event.number >= self.next_event)
            .map(|event| (event.number, event.kind.clone()))
            .collect();
        let mut effects = Vec::new();
        for (number, kind) in new {
            self.next_event = number + 1;
            let note = notes::notification(self.words(), &kind, own);
            let Some((title, body)) = note.filter(|_| self.settings.notify) else {
                continue;
            };
            if self.limiter.offer(now) {
                effects.extend(self.notify(title, body, number));
            }
        }
        effects
    }

    pub(crate) fn notify(&self, title: String, body: String, event: u64) -> Vec<Effect> {
        if self.is_mute {
            return Vec::new();
        }
        vec![Effect::Notify { title, body, event }]
    }

    /// The name of a device that is or was one of ours.
    pub(crate) fn name_of(&self, device: DeviceId) -> Option<String> {
        let mut devices = self.devices.iter();
        devices
            .find(|known| known.id == device)
            .map(|known| known.name.as_str().to_owned())
    }

    /// The page after everything about devices in the first setup, or outside of it.
    fn after_devices(&self) -> Page {
        match self.owner() {
            _ if !self.in_setup => Page::Tab(Tab::Devices),
            Owner::Interface if !self.is_phone() => Page::Setup(Step::Login),
            // Whoever runs it has decided when it starts.
            _ => self.last_step(),
        }
    }

    fn close(&mut self) -> Vec<Effect> {
        self.hide_revealed();
        if self.around.knows_closing || self.page == Page::Closing {
            let mut effects = self.dismiss();
            if !effects.contains(&Effect::HideWindow) {
                effects.push(Effect::HideWindow);
            }
            return effects;
        }
        if self.page == Page::Quitting {
            self.page = Page::Closing;
        } else {
            self.ask(Page::Closing);
        }
        Vec::new()
    }

    /// Shows a question. [`Self::dismiss`] leads back.
    fn ask(&mut self, question: Page) {
        // Two quick clicks are only one question.
        if self.page != question {
            self.behind
                .push(std::mem::replace(&mut self.page, question));
        }
    }

    fn go_back(&mut self) {
        self.page = self.behind.pop().unwrap_or(Page::Tab(Tab::Recent));
    }

    /// Leaves a question.
    fn dismiss(&mut self) -> Vec<Effect> {
        match self.page {
            Page::Closing => {
                self.around.knows_closing = true;
                self.go_back();
                vec![Effect::RememberClosing, Effect::HideWindow]
            }
            Page::Quitting
            | Page::Clearing
            | Page::StartingOver
            | Page::Replacing
            | Page::RemovingExtension
            | Page::AllowingExtensions
            | Page::LoggingOut
            | Page::Accepting => {
                self.invitation = None;
                self.go_back();
                Vec::new()
            }
            // Later, there is nothing to go back to.
            Page::Moving if self.can_leave() => {
                self.go_back();
                Vec::new()
            }
            Page::Removing(_) => {
                self.page = Page::Tab(Tab::Devices);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Gets a new pairing code.
    fn add(&mut self) -> Vec<Effect> {
        self.page = Page::Adding;
        self.offer = None;
        self.busy = Some(Text::Working);
        vec![Effect::Ask(Purpose::Code, Request::PairStart)]
    }

    fn act(&mut self, action: Action, fields: &Fields, now: Duration) -> Vec<Effect> {
        // Typing is no reason to remove what is on the page.
        if action != Action::Search {
            self.problem = None;
            self.message = None;
        }
        let field = |id| fields.get(id).map(|text| text.trim().to_owned());
        let command = |purpose, command| vec![Effect::Ask(purpose, Request::Command(command))];
        match action {
            Action::Go(tab) => {
                self.hide_revealed();
                self.behind.clear();
                self.page = Page::Tab(tab);
                if !matches!(self.searching, Some(Search::Running { .. })) {
                    self.searching = None;
                }
            }
            Action::Open => return vec![Effect::ShowWindow],
            Action::Dismiss => return self.dismiss(),

            Action::Setup(step) => {
                self.name = field(NAME).unwrap_or(std::mem::take(&mut self.name));
                self.other_id = field(ID).unwrap_or(std::mem::take(&mut self.other_id));
                self.page = Page::Setup(step);
                if std::mem::take(&mut self.around.is_new) {
                    return vec![Effect::Connect { later: false }];
                }
            }
            Action::TakeName => {
                self.name = field(NAME).unwrap_or_default();
                match DeviceName::new(self.name.as_str()) {
                    Ok(_) => self.page = Page::Setup(Step::Kind),
                    Err(_) => self.problem = Some(Trouble::NameInvalid.into()),
                }
            }
            Action::Found => {
                let Ok(name) = DeviceName::new(self.name.as_str()) else {
                    self.problem = Some(Trouble::NameInvalid.into());
                    self.page = Page::Setup(Step::Name);
                    return Vec::new();
                };
                self.busy = Some(Text::Working);
                return command(Purpose::Found, Command::Init { name: Some(name) });
            }
            Action::OtherNetwork(on) => self.in_other_network = on,
            Action::Join => {
                if self.take_code(field(CODE), field(ID)) {
                    return match self.moving {
                        Some(_) => self.enter_code(now),
                        None => self.send_join(),
                    };
                }
            }
            Action::JoinAgain if self.can_leave() => return self.leave(now),
            Action::JoinAgain if self.moving.is_some() => return self.enter_code(now),
            Action::JoinAgain => {
                self.page = Page::Setup(Step::Join);
                return self.send_join();
            }
            Action::PlanLogin(on) => self.plan_login = on,
            Action::TakeLogin if !self.plan_login => self.page = self.last_step(),
            Action::TakeLogin => return self.set_login(true, now),
            Action::Finish => {
                (self.in_setup, self.was_sending) = (false, false);
                self.page = Page::Tab(Tab::Recent);
            }

            Action::Add => return self.add(),
            Action::EndAdding => {
                self.page = self.after_devices();
                let offer = self.offer.take();
                let is_open = offer.is_some_and(|offer| offer.outcome == PairingReport::Waiting);
                if is_open {
                    return vec![Effect::Ask(Purpose::EndCode, Request::PairStop)];
                }
            }
            Action::AskMove => self.ask_to_move(),
            // It would only be worse off if the background service does not work.
            Action::Move if self.can_leave() && self.link == Link::Up => {
                if self.take_code(field(CODE), field(ID)) {
                    return self.leave(now);
                }
            }
            Action::Move => {}
            Action::AskRemove(device) => self.page = Page::Removing(device),
            // Only what the question was about.
            Action::Remove(device) if self.page == Page::Removing(device) => {
                self.busy = Some(Text::Working);
                let cascade = false;
                return command(Purpose::Remove(device), Command::Revoke { device, cascade });
            }
            Action::Remove(_) => {}

            Action::Copy(hash) => {
                self.fetching = None;
                self.chose_image = self.is_image(&hash);
                if let Ok(hash) = hash.parse::<HashPrefix>() {
                    return command(Purpose::Copy, Command::Copy(Selection::Hash(hash)));
                }
            }
            Action::Reveal(hash) if self.is_image(&hash) => {
                self.revealed_images.insert(hash);
            }
            Action::Reveal(hash) => {
                let request = Request::History { show: true };
                return vec![Effect::Ask(Purpose::Reveal(hash), request)];
            }
            Action::Search => self.search = field(SEARCH).unwrap_or_default(),

            Action::Pause(minutes) => {
                let end = |minutes| now + Duration::from_secs(60 * u64::from(minutes));
                let until = minutes.map(|minutes| milliseconds(end(minutes)));
                return command(Purpose::Pause, Command::Pause(Pause { until }));
            }
            Action::Resume => return command(Purpose::Pause, Command::Resume),

            Action::StartService => {
                self.link = Link::Starting;
                (self.was_connected, self.started, self.since) = (false, false, None);
                return vec![Effect::Connect { later: false }];
            }
            Action::RestartService => return self.restart(now),
            Action::AskReplace if !self.around.lasting => {
                self.problem = Some(Trouble::WrongPlace.into());
            }
            Action::AskReplace if self.starts_other_copy() => self.ask(Page::Replacing),
            Action::Replace if self.page == Page::Replacing => {
                self.busy = Some(Text::Working);
                self.expect_start(now);
                return vec![Effect::Replace];
            }
            // There is nothing to replace, or nobody was asked.
            Action::AskReplace | Action::Replace => {}
            Action::Check => {
                self.page = Page::Tab(Tab::Check);
                self.report = None;
                self.busy = Some(Text::CheckRunning);
                let mut effects = vec![
                    Effect::Ask(Purpose::Program, Request::Diagnose),
                    Effect::Check,
                ];
                effects.extend(self.look_at_extension());
                return effects;
            }
            Action::AskRemoveExtension
            | Action::RemoveExtension
            | Action::EnableExtension
            | Action::AskLogOut
            | Action::LogOut => return self.change_extension(&action),

            Action::SetLanguage(language) => return vec![Effect::Save(Change::Language(language))],
            Action::SetLogin(on) => return self.set_login(on, now),
            Action::SetHide(on) => return vec![Effect::Save(Change::HidePreviews(on))],
            Action::SetNotify(on) => return vec![Effect::Save(Change::Notify(on))],
            Action::SetImages(on) => return vec![Effect::Save(Change::Images(on))],
            Action::SetDirection(direction) => {
                return vec![Effect::Save(Change::Direction(direction))];
            }
            Action::SetLocalOnly(on) => return vec![Effect::Save(Change::LocalOnly(on))],
            Action::AskClear if !self.copies.is_empty() => self.ask(Page::Clearing),
            Action::Clear if self.page == Page::Clearing => {
                self.busy = Some(Text::Working);
                return command(Purpose::Clear, Command::ClearHistory);
            }
            // There is nothing to clear, or nobody was asked.
            Action::AskClear | Action::Clear => {}
            Action::AskStartOver => self.ask(Page::StartingOver),
            Action::StartOver if self.page == Page::StartingOver => {
                self.busy = Some(Text::Working);
                self.expect_start(now);
                return vec![Effect::StartOver];
            }
            Action::StartOver => {}

            Action::SetCheckUpdates(on) => return vec![Effect::Save(Change::CheckUpdates(on))],
            Action::CheckUpdate => return self.look_at_once(now),
            Action::SkipUpdate => return self.skip_update(),
            Action::Download => return vec![Effect::OpenDownloads],
            Action::Scan => return self.scan(),
            Action::Accept => return self.accept_invitation(now),
            Action::Allow(permit) => return vec![Effect::AskPermit(permit)],
            Action::OpenSystem => return vec![Effect::OpenSystem],
            Action::SendClipboard => return self.send_clipboard(),
            Action::SetSendOnOpen(on) => return vec![Effect::Save(Change::SendOnOpen(on))],
            Action::SetFetchOnMetered(on) => {
                return vec![Effect::Save(Change::FetchOnMetered(on))];
            }
            Action::SetLargeImages(what) => return vec![Effect::Save(Change::LargeImages(what))],
            Action::SetKeep(on) => return self.set_keep(on),

            // Nothing goes on running.
            Action::AskQuit if self.around.is_new => return vec![Effect::Quit],
            Action::AskQuit => {
                match self.page {
                    Page::Quitting | Page::Closing => self.page = Page::Quitting,
                    _ => self.ask(Page::Quitting),
                }
                return vec![Effect::ShowWindow];
            }
            Action::Quit => return vec![Effect::Quit],
        }
        Vec::new()
    }

    fn is_image(&self, hash: &str) -> bool {
        let mut copies = self.copies.iter();
        copies.any(|copy| copy.hash == hash && copy.image.is_some())
    }

    fn set_login(&mut self, on: bool, now: Duration) -> Vec<Effect> {
        if on && !self.around.lasting {
            self.problem = Some(Trouble::WrongPlace.into());
            return Vec::new();
        }
        // A second one could not start as long as that is running.
        if on && self.link == Link::Up && self.owner() == Owner::Other {
            self.problem = Some(Trouble::ServiceForeign.into());
            return Vec::new();
        }
        self.busy = Some(Text::Working);
        self.expect_start(now);
        vec![Effect::SetLogin(on)]
    }

    /// Looks whether a code and an id can be right, and keeps them for joining.
    fn take_code(&mut self, code: Option<String>, id: Option<String>) -> bool {
        let digits = code.unwrap_or_default();
        let digits = digits.chars().filter(|c| !c.is_whitespace() && *c != '-');
        // Some keyboards for Chinese type wide digits.
        let digits = digits.map(|c| match c {
            '０'..='９' => char::from_u32(u32::from(c) - u32::from('０') + 0x30).unwrap_or(c),
            c => c,
        });
        let Ok(code) = digits.collect::<String>().parse::<PairingCode>() else {
            self.other_id = id.unwrap_or_default();
            self.problem = Some(Trouble::CodeInvalid.into());
            return false;
        };
        let mut peer = None;
        if self.in_other_network {
            self.other_id = id.unwrap_or_default();
            match self.other_id.parse::<PeerAddr>() {
                Ok(found) => peer = Some(found),
                Err(_) => {
                    self.problem = Some(Trouble::IdInvalid.into());
                    return false;
                }
            }
        }
        let name = DeviceName::new(self.name.as_str()).ok();
        self.joining = Some(Request::PairJoin { code, peer, name });
        true
    }

    fn send_join(&mut self) -> Vec<Effect> {
        let Some(request) = self.joining.clone() else {
            return Vec::new();
        };
        self.busy = Some(Text::JoinRunning);
        vec![Effect::Ask(Purpose::Join, request)]
    }
}

fn is_here(copy: &HistoryReport) -> bool {
    copy.image
        .is_some_and(|image| image.state == ImageState::Here)
}

pub(crate) fn milliseconds(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

fn join_trouble(problem: JoinProblem) -> Trouble {
    match problem {
        JoinProblem::NobodyFound => Trouble::NobodyFound,
        JoinProblem::NobodyReachable => Trouble::NobodyReachable,
        JoinProblem::NobodyOpen | JoinProblem::NotOpen => Trouble::NobodyOpen,
        JoinProblem::NoDiscovery => Trouble::SearchOff,
        JoinProblem::Unreachable => Trouble::Unreachable,
        JoinProblem::WrongDevice => Trouble::WrongDevice,
        JoinProblem::WrongCode => Trouble::WrongCode,
        JoinProblem::Interrupted => Trouble::Interrupted,
        JoinProblem::Refused => Trouble::Refused,
        JoinProblem::NotPossible => Trouble::JoinImpossible,
    }
}
