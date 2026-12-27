//! Connecting a computer that is set up already to the other devices of the user.
//!
//! A device belongs to one group for all its life, so this one starts over and joins with
//! its new identity (see docs/DECISIONS.md). To the user, that is one step.

use std::time::Duration;

use rclinc_client::{GroupReport, JoinProblem};

use super::{Model, join_trouble};
use crate::{
    effect::{Effect, Page, Tab},
    text::{Text, Trouble},
};

/// How long all of it may take. The page says so.
const LIMIT: Duration = Duration::from_secs(60);

/// How long the background service needs at most to enter a code at a device it was told.
const ATTEMPT: Duration = Duration::from_secs(20);

/// Before trying again to reach a device.
const PAUSE: Duration = Duration::from_secs(2);

/// How far it has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Nothing has changed, and the user can still go back.
    Planned,
    /// The old identity goes.
    Leaving,
    /// The background service starts with a new one.
    Starting,
    /// The code is being entered.
    Joining,
    /// The other devices have let it in, and it waits for the list of them.
    Arriving,
    /// It has left its devices, and has no new ones. The user has to do something.
    Stranded,
}

#[derive(Debug, Clone)]
pub(crate) struct Moving {
    pub(crate) stage: Stage,
    /// When the user should know what has become of it.
    until: Duration,
    /// When to enter the code again. Only if the other device has not seen it yet.
    again: Option<Duration>,
    /// Why entering the code did not work, in the words of the background service.
    reason: String,
}

impl Model {
    fn stage(&self) -> Option<Stage> {
        self.moving.as_ref().map(|moving| moving.stage)
    }

    /// Only as long as its page is there, perhaps behind a question.
    pub(super) fn forget_moving(&mut self) {
        if self.page != Page::Moving && !self.behind.contains(&Page::Moving) {
            self.moving = None;
        }
    }

    /// Explains what would happen. On that page already, only the last problem goes.
    pub(super) fn ask_to_move(&mut self) {
        let status = self.status.as_ref();
        let Some(status) = status.filter(|_| self.page != Page::Moving) else {
            return;
        };
        if !matches!(status.group, GroupReport::Member | GroupReport::Revoked) {
            return;
        }
        self.name = status.name.as_str().to_owned();
        self.other_id.clear();
        self.in_other_network = false;
        self.joining = None;
        self.moving = Some(Moving {
            stage: Stage::Planned,
            until: Duration::ZERO,
            again: None,
            reason: String::new(),
        });
        self.ask(Page::Moving);
    }

    pub(super) fn can_leave(&self) -> bool {
        self.page == Page::Moving && self.stage() == Some(Stage::Planned) && self.busy.is_none()
    }

    /// Leaves the devices so far. The code has been checked before, as far as that is
    /// possible, and is in `joining`.
    pub(super) fn leave(&mut self, now: Duration) -> Vec<Effect> {
        let (true, Some(moving)) = (self.joining.is_some(), &mut self.moving) else {
            return Vec::new();
        };
        moving.stage = Stage::Leaving;
        moving.until = now + LIMIT;
        self.busy = Some(Text::MoveRunning);
        self.expect_start(now);
        vec![Effect::StartOver]
    }

    /// The old identity is gone, or not. Returns whether that was part of this.
    pub(super) fn has_left(&mut self, result: &Result<(), String>, now: Duration) -> bool {
        let Some(moving) = &mut self.moving else {
            return false;
        };
        if moving.stage != Stage::Leaving {
            return false;
        }
        match result {
            Ok(()) => {
                moving.stage = Stage::Starting;
                self.busy = Some(Text::MoveRunning);
                self.forget_devices();
                // It may have taken a while, and the background service only starts now.
                self.expect_start(now);
            }
            Err(reason) => {
                moving.stage = Stage::Planned;
                self.fail(Trouble::StartOverFailed, reason.as_str());
            }
        }
        true
    }

    /// The background service answers.
    pub(super) fn join_after_start(&mut self, now: Duration) -> Vec<Effect> {
        match self.stage() {
            Some(Stage::Starting) => self.enter_code(now),
            _ => Vec::new(),
        }
    }

    /// Joins, after the start or because the user wants to try again.
    pub(super) fn enter_code(&mut self, now: Duration) -> Vec<Effect> {
        let Some(moving) = &mut self.moving else {
            return Vec::new();
        };
        if moving.stage == Stage::Stranded {
            moving.until = now + LIMIT;
        }
        moving.stage = Stage::Joining;
        moving.again = None;
        self.send_join()
    }

    /// Joining has failed. Returns whether that was part of this. The reason follows.
    pub(super) fn note_failure(&mut self, reason: &str) -> bool {
        let moving = self.moving.as_mut();
        let Some(moving) = moving.filter(|moving| moving.stage == Stage::Joining) else {
            return false;
        };
        reason.clone_into(&mut moving.reason);
        true
    }

    /// Why joining has failed, if that is known. Returns whether that was part of this.
    pub(super) fn explain_failure(&mut self, why: Option<JoinProblem>, now: Duration) -> bool {
        let moving = self.moving.as_mut();
        let Some(moving) = moving.filter(|moving| moving.stage == Stage::Joining) else {
            return false;
        };
        // The connection may need a moment after the start. This is the only problem that
        // comes before the code is sent (S9) and not only after a long search.
        let is_early = now + PAUSE + ATTEMPT <= moving.until;
        if why == Some(JoinProblem::Unreachable) && is_early {
            moving.again = Some(now + PAUSE);
            return true;
        }
        moving.stage = Stage::Stranded;
        let reason = std::mem::take(&mut moving.reason);
        self.fail(why.map_or(Trouble::RequestFailed, join_trouble), reason);
        true
    }

    /// The other devices have let this one in. Returns whether that was part of this.
    pub(super) fn has_joined(&mut self, now: Duration) -> bool {
        let Some(moving) = &mut self.moving else {
            return false;
        };
        moving.stage = Stage::Arriving;
        self.joining = None;
        self.go_on_moving(now);
        true
    }

    /// Looks whether it is time for the next step.
    pub(super) fn go_on_moving(&mut self, now: Duration) -> Vec<Effect> {
        let group = self.status.as_ref().map(|status| status.group);
        let Some(moving) = &mut self.moving else {
            return Vec::new();
        };
        match moving.stage {
            Stage::Joining if moving.again.is_some_and(|again| now >= again) => {
                return self.enter_code(now);
            }
            Stage::Arriving if group == Some(GroupReport::Member) => {
                self.show_devices();
                self.say(self.language().text(Text::MoveDone).to_owned(), now);
            }
            // The other device may have been turned off. The page about the devices says that
            // it is still needed.
            Stage::Arriving if now >= moving.until => self.show_devices(),
            // Starting over has not been completed, but the identity is another one.
            Stage::Planned if group == Some(GroupReport::None) => moving.stage = Stage::Stranded,
            // Somebody has set it up in another way.
            Stage::Stranded
                if self.busy.is_none() && group.is_some_and(|group| group != GroupReport::None) =>
            {
                self.show_devices();
            }
            _ => {}
        }
        Vec::new()
    }

    /// Leads to the devices. If there is a question in the window, only after that.
    fn show_devices(&mut self) {
        self.busy = None;
        self.behind.clear();
        let devices = Page::Tab(Tab::Devices);
        match self.page {
            Page::Moving => self.page = devices,
            _ => self.behind.push(devices),
        }
    }
}
