//! Everything in rclinc that depends on the operating system.
//!
//! Mostly that is the clipboard: [`ClipboardBackend`] reduces every platform
//! to "the local content changed" and "write this text". The [`platform`]
//! module holds the two other differences, the local control channel and
//! termination signals, so that they are covered by the same cross checks.
#![cfg_attr(not(any(windows, target_os = "macos")), forbid(unsafe_code))]

#[cfg(any(target_os = "linux", all(unix, test)))]
mod gnome;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod mock;
pub mod platform;
mod select;
pub mod testing;
#[cfg(windows)]
mod windows;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod worker;

pub use mock::MockClipboard;
use std::sync::Arc;

use rclinc_core::{ClipText, Sensitivity};
pub use select::{BackendKind, BackendOptions, open};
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

/// Name and health of a backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendStatus {
    /// Name as used in the configuration.
    pub name: &'static str,
    /// How well it works.
    pub health: Health,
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

    /// Reports whatever has changed up to now, then calls `done`.
    ///
    /// Backends that hear about changes at once have nothing left to report.
    fn catch_up(&self, done: Done) {
        done();
    }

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

    fn status(&self) -> BackendStatus {
        BackendStatus {
            name: "none",
            health: Health::Good,
        }
    }
}
