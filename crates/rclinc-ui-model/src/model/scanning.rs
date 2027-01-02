//! Joining by scanning a QR code. It only stands for what the user could type as well, and
//! nothing happens before they have agreed (S36).

use std::time::Duration;

use rclinc_client::Request;
use rclinc_core::{DeviceName, Invitation, ParseInvitationError};

use super::{Model, Problem, Stage};
use crate::{
    effect::{Effect, Page, Step},
    phone::{Grant, Permit},
    text::{Text, Trouble},
};

impl Model {
    /// Whether this page has the button for it, and nothing else is going on.
    fn can_scan(&self) -> bool {
        let is_stranded = self
            .moving
            .as_ref()
            .is_some_and(|it| it.stage == Stage::Stranded);
        let is_right = match self.page {
            Page::Setup(Step::Join) => true,
            Page::Moving => self.can_leave() || is_stranded,
            _ => false,
        };
        is_right && self.busy.is_none()
    }

    pub(crate) fn scan(&mut self) -> Vec<Effect> {
        if !self.can_scan() {
            return Vec::new();
        }
        // The system would not even ask.
        if self.phone.permits.get(&Permit::Camera) == Some(&Grant::Refused) {
            self.problem = Some(Trouble::CameraRefused.into());
            return Vec::new();
        }
        self.wants_camera = true;
        let say = |text| self.words().text(text).to_owned();
        vec![Effect::Scan {
            hint: say(Text::ScanHow),
            cancel: say(Text::Cancel),
        }]
    }

    /// The user has just answered whether the app may use the camera.
    pub(crate) fn explain_camera(&mut self) {
        let Some(grant) = self.phone.permits.get(&Permit::Camera) else {
            return;
        };
        let is_about_camera = |problem: &mut Problem| {
            matches!(
                problem.trouble,
                Trouble::CameraOpen | Trouble::CameraRefused
            )
        };
        if *grant == Grant::Given {
            self.problem.take_if(is_about_camera);
            return;
        }
        if !std::mem::take(&mut self.wants_camera) || !self.can_scan() {
            return;
        }
        self.problem = match grant {
            Grant::Given => None,
            Grant::Open => Some(Trouble::CameraOpen.into()),
            Grant::Refused => Some(Trouble::CameraRefused.into()),
        };
    }

    /// Looks at what was scanned. Nothing happens with it before the user agrees (S36).
    pub(crate) fn take_scanned(&mut self, text: &str) {
        self.wants_camera = false;
        if !self.can_scan() {
            return;
        }
        self.problem = None;
        let own = self.status.as_ref().map(|status| status.id);
        let trouble = match text.parse::<Invitation>() {
            Ok(invitation) if Some(invitation.device()) == own => Trouble::ScanOwn,
            Ok(invitation) => {
                self.invitation = Some(invitation);
                self.ask(Page::Accepting);
                return;
            }
            Err(ParseInvitationError::Foreign) => Trouble::ScanForeign,
            Err(ParseInvitationError::Newer) => Trouble::ScanNewer,
            Err(ParseInvitationError::Damaged) => Trouble::ScanDamaged,
        };
        // What it says stays here. It may be anything.
        self.problem = Some(Problem::from(trouble));
    }

    /// The camera could not be used.
    pub(crate) fn has_not_scanned(&mut self, reason: String) {
        self.wants_camera = false;
        if self.can_scan() {
            self.fail(Trouble::CameraFailed, reason);
        }
    }

    /// The user has looked at the question and agrees.
    pub(crate) fn accept_invitation(&mut self, now: Duration) -> Vec<Effect> {
        if self.page != Page::Accepting {
            return Vec::new();
        }
        self.go_back();
        let Some(invitation) = self.invitation.take() else {
            return Vec::new();
        };
        let name = DeviceName::new(self.name.as_str()).ok();
        self.joining = Some(Request::Accept { invitation, name });
        match self.moving {
            Some(_) if self.can_leave() => self.leave(now),
            Some(_) => self.enter_code(now),
            None => self.send_join(),
        }
    }
}
