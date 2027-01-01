//! The extension that the clipboard needs on GNOME with Wayland: what is wrong with it, and
//! what the user wants to do about it.
//!
//! Nothing here names a path or an extension in an [`Effect`]. What is removed, turned on or
//! ended is decided where it is carried out (S22).

use std::time::Duration;

use super::{Model, Problem};
use crate::{
    effect::{Action, Effect, Extension, Failure, Input, Page, Step},
    text::{Text, Trouble},
};

impl Model {
    /// Looks at the extension if this computer needs one.
    pub(super) fn look_at_extension(&self) -> Option<Effect> {
        self.around
            .needs_extension
            .then_some(Effect::LookAtExtension)
    }

    /// What keeps the extension from working, if that is known.
    pub(crate) fn extension_problem(&self) -> Option<Problem> {
        let (trouble, details) = match self.extension.as_ref()? {
            Extension::Works => return None,
            Extension::NeedsLogin { path } => (Trouble::ExtensionLogin, path.clone()),
            Extension::Covered {
                path,
                obstacle: None,
            } => (Trouble::ExtensionCovered, path.clone()),
            Extension::Covered {
                path,
                obstacle: Some(obstacle),
            } => (Trouble::ExtensionKept, format!("{path}\n{obstacle}")),
            Extension::Off { path, .. } => (Trouble::ExtensionOff, path.clone()),
            Extension::Missing { old } => (
                Trouble::ExtensionMissing,
                old.clone().unwrap_or_else(|| "-".to_owned()),
            ),
            Extension::Fails { path, reason } => {
                (Trouble::ExtensionFails, format!("{path}\n{reason}"))
            }
        };
        Some(Problem {
            trouble,
            details: Some(details),
        })
    }

    /// The last page of the first setup, or the one before if the extension needs something.
    pub(super) fn last_step(&self) -> Page {
        Page::Setup(match self.extension_problem() {
            Some(_) => Step::Extension,
            None => Step::Done,
        })
    }

    /// Takes note of what has become of the extension.
    pub(super) fn follow_extension(&mut self, input: Input, now: Duration) -> Vec<Effect> {
        match input {
            Input::Extension(found) => {
                self.extension = found;
                if self.page == Page::Setup(Step::Extension) && self.busy.is_none() {
                    self.page = self.last_step();
                }
            }
            Input::ExtensionRemoved(Ok(())) => {
                self.leave_question(&Page::RemovingExtension);
                self.say(
                    self.language().text(Text::RemoveExtensionDone).to_owned(),
                    now,
                );
            }
            Input::ExtensionEnabled(Ok(())) => {
                self.leave_question(&Page::AllowingExtensions);
                self.say(
                    self.language().text(Text::ExtensionTurnedOn).to_owned(),
                    now,
                );
                // It is about the time before.
                self.report = None;
                if self.page == Page::Setup(Step::Extension) {
                    self.page = self.last_step();
                }
                let clipboard = self.status.as_ref().and_then(|it| it.clipboard.as_ref());
                if clipboard.is_none_or(|clipboard| clipboard.degraded.is_some()) {
                    // The background service only looks for it when it starts.
                    return self.restart(now);
                }
            }
            Input::LogoutAsked(Ok(())) => self.leave_question(&Page::LoggingOut),
            Input::ExtensionRemoved(Err(Failure { trouble, details }))
            | Input::ExtensionEnabled(Err(Failure { trouble, details }))
            | Input::LogoutAsked(Err(Failure { trouble, details })) => self.fail(trouble, details),
            _ => {}
        }
        Vec::new()
    }

    fn leave_question(&mut self, question: &Page) {
        self.busy = None;
        if self.page == *question {
            self.go_back();
        }
    }

    /// Does what the user wants. Everything but turning on a single extension happens only
    /// after a question, and only if it makes sense at the moment.
    pub(super) fn change_extension(&mut self, action: &Action) -> Vec<Effect> {
        let effect = match (action, self.extension.as_ref(), &self.page) {
            (Action::RemoveExtension, _, Page::RemovingExtension) => Effect::RemoveExtension,
            (Action::LogOut, _, Page::LoggingOut) => Effect::LogOut,
            (Action::EnableExtension, _, Page::AllowingExtensions)
            | (Action::EnableExtension, Some(Extension::Off { all: false, .. }), _) => {
                Effect::EnableExtension
            }
            // Others would begin to run as well.
            (Action::EnableExtension, Some(Extension::Off { all: true, .. }), _) => {
                self.ask(Page::AllowingExtensions);
                return Vec::new();
            }
            (Action::AskRemoveExtension, Some(Extension::Covered { obstacle: None, .. }), _) => {
                self.ask(Page::RemovingExtension);
                return Vec::new();
            }
            (Action::AskLogOut, Some(Extension::NeedsLogin { .. }), _) => {
                self.ask(Page::LoggingOut);
                return Vec::new();
            }
            _ => return Vec::new(),
        };
        self.busy = Some(Text::Working);
        vec![effect]
    }
}
