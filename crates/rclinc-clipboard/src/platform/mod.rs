//! Operating system differences outside the clipboard.
//!
//! The control channel lets the command line talk to a running daemon. Only
//! the user running the daemon can connect to it, and only that user can read the
//! files made by [`create_private_file`].

/// What the system says about its firewall. No system documents what its answers mean for
/// a certain program, so only the clear one has a case of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Firewall {
    /// Turned off.
    Off,
    /// Anything else, in the words of the system. Empty if it says nothing.
    Unknown(String),
}

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{
    ControlListener, ControlStream, connect_control, control_is_private, create_private_file,
    firewall, hang_up, is_private, registry_value, rewind_stderr, service_manager,
    start_in_background, sync_directory, terminated, without_window,
};
#[cfg(windows)]
pub use windows::{
    ControlListener, ControlStream, access, connect_control, control_is_private,
    create_private_file, firewall, hang_up, is_private, registry_value, rewind_stderr,
    service_manager, start_in_background, sync_directory, terminated, without_window,
};
