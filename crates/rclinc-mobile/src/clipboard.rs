//! The clipboard of the phone, as far as the node is concerned.

use std::sync::{Arc, Mutex, PoisonError};

use rclinc_clipboard::{BackendStatus, ClipboardBackend, Done, Health, WriteError};
use rclinc_core::ClipText;

use crate::System;

/// Writes what comes from other devices. It never reports anything by itself: no app may
/// notice what is copied in others (D87).
pub(crate) struct PhoneClipboard {
    system: Arc<dyn System>,
    /// Why the last text could not be written.
    problem: Mutex<Option<String>>,
}

impl PhoneClipboard {
    pub(crate) fn new(system: Arc<dyn System>) -> Self {
        Self {
            system,
            problem: Mutex::default(),
        }
    }
}

impl ClipboardBackend for PhoneClipboard {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        let result = self.system.write_text(text.as_str());
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = result.clone().err();
        result.map_err(WriteError)
    }

    fn settle(&self, done: Done) {
        // Nothing is ever under way.
        done();
    }

    fn status(&self) -> BackendStatus {
        let problem = self.problem.lock().unwrap_or_else(PoisonError::into_inner);
        BackendStatus {
            name: "android",
            health: problem.clone().map_or(Health::Good, Health::Degraded),
            extension: None,
        }
    }
}
