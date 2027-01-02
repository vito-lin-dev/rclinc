//! What the interface for computers and the one for phones have in common: they ask the model
//! what to show, carry out what it wants, and tell it what has come of that.
//!
//! What to show and what to do is decided in `rclinc-ui-model`. What needs a window or something
//! of the system is in `rclinc-gui` and `rclinc-mobile`.
#![forbid(unsafe_code)]

mod driver;
mod screen;
mod self_test;

pub use driver::{
    DIRECTORY, Driver, Host, Inbox, Inputs, Later, Stage, channel, knows_closing, updates,
};
pub use screen::{Report, Screen, Shown};
pub use self_test::{MARKER, PATIENCE, SelfTest, compare};
