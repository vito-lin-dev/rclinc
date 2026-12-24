//! The recent events, kept in memory and written to the log.

use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};

use rclinc_core::{Event, Severity};
use serde::{Deserialize, Serialize};

/// How many events `rclinc events` can show.
const CAPACITY: usize = 200;

/// An event with the time it was noticed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoggedEvent {
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// Whether the event deserves attention.
    pub warning: bool,
    /// What happened.
    pub text: String,
}

/// The most recent events, oldest first.
#[derive(Debug, Default)]
pub(crate) struct EventLog(VecDeque<LoggedEvent>);

impl EventLog {
    pub(crate) fn record(&mut self, event: &Event) {
        let warning = event.severity() == Severity::Warning;
        if warning {
            tracing::warn!("{event}");
        } else {
            tracing::info!("{event}");
        }
        if self.0.len() == CAPACITY {
            self.0.pop_front();
        }
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        self.0.push_back(LoggedEvent {
            time: time.map_or(0, |time| time.as_secs()),
            warning,
            text: event.to_string(),
        });
    }

    pub(crate) fn to_vec(&self) -> Vec<LoggedEvent> {
        self.0.iter().cloned().collect()
    }
}
