//! What keeps the extension for GNOME Shell from working, and how to change that.
//!
//! On GNOME with Wayland, rclinc needs its extension (see `gnome-extension/`). GNOME Shell takes
//! the one in the home directory of the user before the one that a package has installed, and
//! reads both only once, at login. So there are several reasons for which the right one may not
//! be in use, and each needs something else.
//!
//! Nothing here takes a path or a name from the caller: it is always about the extension of
//! rclinc in this session.

#[cfg(any(target_os = "linux", all(unix, test)))]
mod files;
#[cfg(any(target_os = "linux", all(unix, test)))]
mod shell;

use std::{fmt, path::PathBuf};

/// How things are with the extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// GNOME Shell runs one that fits.
    Works,
    /// The right one is installed, but GNOME Shell only notices that at the next login.
    NeedsLogin {
        /// Where the right one is.
        path: PathBuf,
    },
    /// An old copy in the home directory is used instead of the new one.
    Covered {
        /// The old copy.
        path: PathBuf,
        /// Why rclinc does not remove it, if that is so.
        obstacle: Option<Obstacle>,
    },
    /// The right one is there, but turned off.
    Off {
        /// Where it is.
        path: PathBuf,
        /// Whether that is because all extensions of the user are turned off.
        all: bool,
    },
    /// There is none, or only one that is too old.
    Missing {
        /// The one that is too old.
        old: Option<PathBuf>,
    },
    /// The right one is turned on, and does not work nevertheless.
    Fails {
        /// Where it is.
        path: PathBuf,
        /// What GNOME Shell says.
        reason: String,
    },
}

/// Why rclinc does not remove a copy of the extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// The directory, one above it or something in it is a symbolic link.
    Link,
    /// It is not in the home directory of the user.
    Elsewhere,
    /// There is something in it that does not belong to the extension of rclinc.
    Foreign,
}

impl fmt::Display for Obstacle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Link => "a symbolic link leads to it or is in it",
            Self::Elsewhere => "it is not in the home directory",
            Self::Foreign => "it contains something that does not belong to rclinc",
        })
    }
}

/// Whether the clipboard of this session needs the extension: with GNOME on Wayland.
pub fn is_needed() -> bool {
    cfg!(target_os = "linux") && crate::select::is_gnome_on_wayland()
}

/// Finds out how things are. Fails if that is not possible, for example without GNOME Shell.
pub async fn look() -> Result<Condition, String> {
    #[cfg(target_os = "linux")]
    return shell::look(&shell::connect().await?, &files::Places::of_session()?).await;
    #[cfg(not(target_os = "linux"))]
    Err(NOT_HERE.to_owned())
}

/// Removes the old copy in the home directory that is used instead of the new one. Looks
/// again whether it is one, and refuses everything else. The running GNOME Shell keeps what it
/// has loaded until the next login, so texts are shared until then.
pub fn remove_old() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return files::Places::of_session()?.remove_old();
    #[cfg(not(target_os = "linux"))]
    Err(NOT_HERE.to_owned())
}

/// Turns the extension on, and all extensions of the user if they are turned off. Waits until
/// it works.
pub async fn enable() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return shell::enable(&shell::connect().await?, shell::PATIENCE).await;
    #[cfg(not(target_os = "linux"))]
    Err(NOT_HERE.to_owned())
}

/// Asks the system to end the session. It shows its own dialog, in which the user decides.
pub async fn log_out() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return shell::log_out(&shell::connect().await?).await;
    #[cfg(not(target_os = "linux"))]
    Err(NOT_HERE.to_owned())
}

#[cfg(not(target_os = "linux"))]
const NOT_HERE: &str = "there is no GNOME Shell on this system";
