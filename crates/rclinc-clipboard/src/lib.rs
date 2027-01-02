//! Everything in rclinc that depends on the operating system.
//!
//! Mostly that is the clipboard: [`ClipboardBackend`] reduces every platform
//! to "the local content changed" and "write this text". The [`platform`]
//! module holds the two other differences, the local control channel and
//! termination signals, so that they are covered by the same cross checks.
#![cfg_attr(not(any(windows, target_os = "macos")), forbid(unsafe_code))]

pub mod extension;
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

use rclinc_core::{ClipText, Image, ImageData, Sensitivity};
use rclinc_image::{Fingerprint, ImageError};
pub use select::{BackendKind, BackendOptions, open};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A change of the local clipboard. It is about a text, unless there is only an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardChange {
    /// The new text. Backends leave it empty if the content is sensitive and they can
    /// tell without reading it, whatever it is.
    pub text: ClipText,
    /// The new image, if the change is about one.
    pub image: Option<CopiedImage>,
    /// Whether the source marked the text as sensitive.
    pub sensitivity: Sensitivity,
}

/// An image that somebody has copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiedImage {
    /// A valid image within the limits.
    Read {
        /// The image.
        image: Image,
        /// What its pixels look like. The bytes of an image change when a system converts it.
        fingerprint: Fingerprint,
    },
    /// It exceeds the limits, so it was not read, or not to the end.
    TooLarge,
}

impl CopiedImage {
    /// Checks a PNG file from the clipboard. `None` if it is not a valid one.
    pub fn from_png(data: ImageData) -> Option<Self> {
        Self::from_result(Ok(data))
    }

    /// The same after a conversion, which may have failed.
    fn from_result(png: Result<ImageData, ImageError>) -> Option<Self> {
        let read = png.and_then(|png| {
            let checked = rclinc_image::check(png.as_bytes())?;
            Ok(Self::Read {
                image: Image::png(checked.width, checked.height, png),
                fingerprint: checked.fingerprint,
            })
        });
        match read {
            Ok(read) => Some(read),
            Err(ImageError::TooLarge) => Some(Self::TooLarge),
            Err(error) => {
                tracing::debug!("ignored a copied image: {error}");
                None
            }
        }
    }

    /// The report about it. Nothing on Android may see what was copied elsewhere.
    #[cfg(not(target_os = "android"))]
    fn into_change(self) -> ClipboardChange {
        ClipboardChange {
            text: ClipText::new(""),
            image: Some(self),
            sensitivity: Sensitivity::NotSensitive,
        }
    }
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
/// Images are only reported by backends that say so, and files never. A backend may or may not
/// report the texts it wrote itself; the engine recognises them. It does not report the images it
/// wrote itself, as far as the platform lets it tell.
pub trait ClipboardBackend: Send {
    /// Puts a text into the clipboard. May return before it is visible.
    fn write(&self, text: &ClipText) -> Result<(), WriteError>;

    /// Whether this backend reads and writes images. The others leave them alone.
    fn handles_images(&self) -> bool {
        false
    }

    /// Puts an image into the clipboard, like [`ClipboardBackend::write`].
    fn write_image(&self, image: &Image) -> Result<(), WriteError> {
        self.write_image_then(image, Box::new(|| {}))
    }

    /// The same, and calls `written` as soon as the image is there: whatever is reported
    /// afterwards was copied after that. Without that certainty, `written` is never called.
    fn write_image_then(&self, _image: &Image, _written: Done) -> Result<(), WriteError> {
        Err(WriteError("it does not take images".to_owned()))
    }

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
