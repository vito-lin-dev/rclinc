//! For backends that hear about a change first and get the text later.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{ClipboardChange, OnChange};

/// Passes changes on, but none that has been overtaken in the meantime.
///
/// The program that owns the clipboard can take its time to hand out a text. Until
/// then somebody may have copied something else, or a pause may have ended.
pub(crate) struct Reports {
    on_change: OnChange,
    /// Goes up with every change and with every [`Reports::settle`].
    latest: Mutex<u64>,
}

/// Belongs to one change of the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ticket(u64);

impl Reports {
    pub(crate) fn new(on_change: OnChange) -> Self {
        Self {
            on_change,
            latest: Mutex::default(),
        }
    }

    fn latest(&self) -> MutexGuard<'_, u64> {
        self.latest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The clipboard has just changed.
    pub(crate) fn begin(&self) -> Ticket {
        let mut latest = self.latest();
        *latest += 1;
        Ticket(*latest)
    }

    /// The ticket of whatever happened last.
    pub(crate) fn current(&self) -> Ticket {
        Ticket(*self.latest())
    }

    /// Reports a change, unless something has happened since.
    pub(crate) fn finish(&self, ticket: Ticket, change: ClipboardChange) {
        // Locked until the report is out, so that none comes after `settle`.
        let latest = self.latest();
        if ticket.0 == *latest {
            (self.on_change)(change);
        }
    }

    /// Our own content has just replaced whatever was there. Returns whether that is certain
    /// to be the last thing that happened: nothing may have begun since `before`. Then nothing
    /// older will be reported any more.
    pub(crate) fn overtake(&self, before: Ticket) -> bool {
        let mut latest = self.latest();
        let is_last = before.0 == *latest;
        if is_last {
            *latest += 1;
        }
        is_last
    }

    /// Nothing that has begun up to now will be reported any more.
    pub(crate) fn settle(&self) {
        self.begin();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc::channel};

    use rclinc_core::{ClipText, Sensitivity};

    use super::*;

    #[test]
    fn invariant_s17_a_text_that_arrives_late_is_not_reported() {
        let (sender, reports) = channel();
        let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
            let _ = sender.send(change.text.as_str().to_owned());
        });
        let clipboard = Reports::new(on_change);
        let change = |text: &str| ClipboardChange {
            text: ClipText::new(text),
            image: None,
            sensitivity: Sensitivity::NotSensitive,
        };
        let ticket = clipboard.begin();
        clipboard.finish(ticket, change("in time"));

        let overtaken = clipboard.begin();
        let newer = clipboard.begin();
        clipboard.finish(overtaken, change("overtaken"));
        clipboard.finish(newer, change("newer"));

        let late = clipboard.begin();
        clipboard.settle();
        clipboard.finish(late, change("late"));
        let ticket = clipboard.begin();
        clipboard.finish(ticket, change("afterwards"));

        let reports: Vec<_> = reports.try_iter().collect();
        assert_eq!(reports, ["in time", "newer", "afterwards"]);
    }

    #[test]
    fn invariant_s28_what_our_image_has_replaced_is_not_reported() {
        let (sender, reports) = channel();
        let clipboard = Reports::new(Arc::new(move |change: ClipboardChange| {
            let _ = sender.send(change.text.as_str().to_owned());
        }));
        let change = |text: &str| ClipboardChange {
            text: ClipText::new(text),
            image: None,
            sensitivity: Sensitivity::NotSensitive,
        };
        let replaced = clipboard.begin();
        let before = clipboard.current();
        assert!(clipboard.overtake(before));
        clipboard.finish(replaced, change("replaced"));

        // This may have been before our image or after it.
        let before = clipboard.current();
        let unclear = clipboard.begin();
        assert!(!clipboard.overtake(before));
        clipboard.finish(unclear, change("unclear"));
        assert_eq!(reports.try_iter().collect::<Vec<_>>(), ["unclear"]);
    }
}
