//! Operating system differences outside the clipboard.
//!
//! The control channel lets the command line talk to a running daemon. Only
//! the user running the daemon can connect to it.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{ControlListener, ControlStream, connect_control, sync_directory, terminated};
#[cfg(windows)]
pub use windows::{ControlListener, ControlStream, connect_control, sync_directory, terminated};
