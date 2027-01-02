//! The recent events, kept in memory and written to the log.

use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};

use rclinc_client::{EventKind, LoggedEvent};
use rclinc_core::{Event, Severity};

/// How many events `rclinc events` can show.
const CAPACITY: usize = 200;

/// The most recent events, oldest first.
#[derive(Debug, Default)]
pub(crate) struct EventLog {
    recent: VecDeque<LoggedEvent>,
    /// How many there were in all.
    pub(crate) count: u64,
}

impl EventLog {
    pub(crate) fn record(&mut self, event: &Event, kind: EventKind) {
        let warning = event.severity() == Severity::Warning;
        if warning {
            tracing::warn!("{event}");
        } else {
            tracing::info!("{event}");
        }
        if self.recent.len() == CAPACITY {
            self.recent.pop_front();
        }
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        self.recent.push_back(LoggedEvent {
            time: time.map_or(0, |time| time.as_secs()),
            warning,
            text: event.to_string(),
            kind,
            number: self.count,
        });
        self.count += 1;
    }

    pub(crate) fn to_vec(&self) -> Vec<LoggedEvent> {
        self.recent.iter().cloned().collect()
    }
}
