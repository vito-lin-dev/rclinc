//! Everything in rclinc that depends on the operating system.
//!
//! Mostly that is the clipboard: [`ClipboardBackend`] reduces every platform
//! to "the local content changed" and "write this text". The [`platform`]
//! module holds the two other differences, the local control channel and
//! termination signals, so that they are covered by the same cross checks.
#![cfg_attr(not(any(windows, target_os = "macos")), forbid(unsafe_code))]

#[cfg(any(target_os = "linux", all(unix, test)))]
mod gnome;
#[cfg(any(windows, test))]
mod line_breaks;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod mock;
pub mod notify;
pub mod platform;
#[cfg(any(target_os = "linux", all(unix, test)))]
mod reports;
mod select;
pub mod service;
pub mod testing;
#[cfg(windows)]
mod windows;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod worker;

pub use mock::MockClipboard;
use std::sync::Arc;

use rclinc_core::{ClipText, Sensitivity};
pub use select::{BackendKind, BackendOptions, open};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A change of the local clipboard text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardChange {
    /// The new text. Backends leave it empty if it is sensitive and they can
    /// tell without reading it.
    pub text: ClipText,
    /// Whether the source marked the text as sensitive.
    pub sensitivity: Sensitivity,
}

/// Receives the changes a backend reports. Must return quickly.
pub type OnChange = Arc<dyn Fn(ClipboardChange) + Send + Sync>;

/// How well a backend works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// Everything works.
    Good,
    /// It works only partially, for the given reason.
    Degraded(String),
}

/// How the extension for GNOME Shell compares to this program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Extension {
    /// Both know the same interface.
    Fits,
    /// The extension is older.
    Older,
    /// The extension is newer.
    Newer,
}

/// Name and health of a backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendStatus {
    /// Name as used in the configuration.
    pub name: &'static str,
    /// How well it works.
    pub health: Health,
    /// Whether the extension of the desktop fits, for the backend that needs one.
    pub extension: Option<Extension>,
}

/// Called once, from any thread.
pub type Done = Box<dyn FnOnce() + Send>;

/// Writing to the clipboard failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("cannot write to the clipboard: {0}")]
pub struct WriteError(pub String);

/// The clipboard of one platform.
///
/// Changes are reported through the [`OnChange`] callback given at creation.
/// The content present at that time is the baseline and is not reported.
/// Content other than text is never reported. A backend may or may not report
/// its own writes; the engine recognises them.
pub trait ClipboardBackend: Send {
    /// Puts a text into the clipboard. May return before it is visible.
    fn write(&self, text: &ClipText) -> Result<(), WriteError>;

    /// Settles what is under way, then calls `done`.
    ///
    /// Changes made before this call have been reported by then or never will be. A
    /// text that could not be written yet is given up. The daemon needs this when a
    /// pause begins or ends. There is no default, because forgetting it would send
    /// texts copied during a pause.
    fn settle(&self, done: Done);

    /// Name and health.
    fn status(&self) -> BackendStatus;
}

/// Stands in where there is no clipboard. Never reports and never writes.
#[derive(Debug, Default)]
pub struct NoClipboard;

impl ClipboardBackend for NoClipboard {
    fn write(&self, _text: &ClipText) -> Result<(), WriteError> {
        Ok(())
    }

    fn settle(&self, done: Done) {
        done();
    }

    fn status(&self) -> BackendStatus {
        BackendStatus {
            name: "none",
            health: Health::Good,
            extension: None,
        }
    }
}
