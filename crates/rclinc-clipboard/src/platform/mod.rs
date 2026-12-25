//! Operating system differences outside the clipboard.
//!
//! The control channel lets the command line talk to a running daemon. Only
//! the user running the daemon can connect to it, and only that user can read the
//! files made by [`create_private_file`].

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{
    ControlListener, ControlStream, connect_control, create_private_file, service_manager,
    start_in_background, sync_directory, terminated, without_window,
};
#[cfg(windows)]
pub use windows::{
    ControlListener, ControlStream, access, connect_control, create_private_file, service_manager,
    start_in_background, sync_directory, terminated, without_window,
};
