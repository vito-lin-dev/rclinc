//! When to look for a new version, and what is known about it.

use std::time::Duration;

use rclinc_client::GroupReport;
use rclinc_update::{Problem as Reason, Version};
use serde::{Deserialize, Serialize};

use crate::{
    effect::Effect,
    model::{Link, Model},
    text::{Text, Trouble},
};

/// Between two requests that nobody has asked for.
const DAY: u64 = 24 * 60 * 60;

/// Between two requests, whoever wants them.
const MINUTE: u64 = 60;

/// What the interface remembers about new versions, also after it has ended. Nothing but times
/// and version numbers (S21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// When GitHub was asked for the last time, in seconds since 1970.
    pub asked: Option<u64>,
    /// The newest version at that time.
    pub newest: Option<Version>,
    /// The version that the user does not want to hear about any more.
    pub skipped: Option<Version>,
    /// The version there was a notification about.
    pub told: Option<Version>,
}

/// What has become of the button for looking at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Search {
    /// A request is on its way.
    Running {
        /// Whether the user waits for it.
        wanted: bool,
    },
    /// The last one was only a moment ago.
    TooSoon,
    /// It has failed.
    Failed(Trouble),
}

impl Model {
    /// The version of this program, without the commit.
    fn own_version(&self) -> Option<Version> {
        self.around.version.split(' ').next()?.parse().ok()
    }

    /// The version that is newer than this one, if there is any.
    pub(crate) fn newer_version(&self) -> Option<Version> {
        let newest = self.around.updates.newest?;
        (newest > self.own_version()?).then_some(newest)
    }

    /// The same, unless the user does not want to hear about it.
    pub(crate) fn new_version(&self) -> Option<Version> {
        let newer = self.newer_version()?;
        (self.around.updates.skipped != Some(newer)).then_some(newer)
    }

    /// Whether it may look for new versions without being asked to.
    pub(crate) fn looks_for_updates(&self) -> bool {
        self.settings.check_updates && !self.settings.local_only && self.unreadable.is_none()
    }

    /// Looks for a new version if it is time for that.
    pub(crate) fn look_for_update(&mut self, now: Duration) -> Vec<Effect> {
        let status = self.status.as_ref();
        let is_set_up = status.is_some_and(|status| status.group != GroupReport::None);
        let is_ready = self.link == Link::Up && is_set_up && !self.in_setup;
        if !is_ready || !self.looks_for_updates() || !self.has_waited(DAY, now) {
            return Vec::new();
        }
        self.ask_for_update(false, now)
    }

    /// The user wants to know now.
    pub(crate) fn look_at_once(&mut self, now: Duration) -> Vec<Effect> {
        if let Some(Search::Running { wanted }) = &mut self.searching {
            *wanted = true;
            return Vec::new();
        }
        if !self.has_waited(MINUTE, now) {
            self.searching = Some(Search::TooSoon);
            return Vec::new();
        }
        self.ask_for_update(true, now)
    }

    /// Whether the last request was long enough ago. If it is in the future, the clock was
    /// wrong.
    fn has_waited(&self, seconds: u64, now: Duration) -> bool {
        let now = now.as_secs();
        let asked = self.around.updates.asked;
        asked.is_none_or(|asked| now < asked || now - asked >= seconds)
    }

    fn ask_for_update(&mut self, wanted: bool, now: Duration) -> Vec<Effect> {
        self.searching = Some(Search::Running { wanted });
        // Before the answer, so that a program that is started again and again does not ask
        // again and again.
        self.around.updates.asked = Some(now.as_secs());
        vec![self.remember_updates(), Effect::FindUpdate]
    }

    fn remember_updates(&self) -> Effect {
        Effect::RememberUpdates(self.around.updates)
    }

    pub(crate) fn skip_update(&mut self) -> Vec<Effect> {
        self.around.updates.skipped = self.newer_version();
        vec![self.remember_updates()]
    }

    /// Takes the answer of GitHub.
    pub(crate) fn take_newest(&mut self, newest: Result<Option<Version>, Reason>) -> Vec<Effect> {
        let search = self.searching.take();
        let is_wanted = matches!(search, Some(Search::Running { wanted: true }));
        match newest {
            Err(reason) if is_wanted => {
                self.searching = Some(Search::Failed(trouble(reason)));
                return Vec::new();
            }
            // Nobody has asked, and tomorrow is another day.
            Err(_) => return Vec::new(),
            Ok(newest) => self.around.updates.newest = newest,
        }
        let new = self.new_version();
        let Some(new) = new.filter(|new| self.around.updates.told != Some(*new)) else {
            return vec![self.remember_updates()];
        };
        let mut effects = Vec::new();
        // Whoever has pressed the button sees it.
        if is_wanted || self.settings.notify {
            self.around.updates.told = Some(new);
        }
        effects.push(self.remember_updates());
        if !is_wanted && self.settings.notify {
            let title = self.language().text(Text::NoticeUpdate).to_owned();
            let version = [("version", &*new.to_string())];
            let body = self.language().fill(Text::NoticeUpdateBody, &version);
            // It is about no event of the background service, which goes on with the next one
            // if this cannot be shown.
            effects.extend(self.notify(title, body, self.next_event));
        }
        effects
    }
}

fn trouble(reason: Reason) -> Trouble {
    match reason {
        Reason::Offline => Trouble::UpdateOffline,
        Reason::TooSlow => Trouble::UpdateSlow,
        Reason::TooMany => Trouble::UpdateLimit,
        Reason::NoRelease => Trouble::UpdateNone,
        Reason::Strange => Trouble::UpdateStrange,
    }
}
