//! Finds out whether there is a newer version of rclinc.
//!
//! Only the graphical interface and `rclinc check-update` ask, never the daemon (D73). The
//! answer is not trusted: nothing but a version number in a strict format is taken from it
//! (S24).
#![forbid(unsafe_code)]

#[cfg(feature = "fake")]
pub mod fake;
#[cfg(feature = "request")]
mod request;
mod version;

#[cfg(feature = "request")]
pub use request::{Checker, MAX_ANSWER_BYTES};
pub use version::Version;

/// Where every version can be downloaded. Always this page, whatever an answer says (D75).
pub const DOWNLOADS: &str = "https://github.com/vito-lin-dev/rclinc/releases/latest";

/// The version of this program, without the commit it was built from.
pub const OWN: &str = env!("CARGO_PKG_VERSION");

/// Why it is not known which version is the newest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// There was no connection to GitHub.
    Offline,
    /// GitHub did not answer in time.
    TooSlow,
    /// There were too many requests from this network.
    TooMany,
    /// GitHub knows of no released version.
    NoRelease,
    /// The answer was not as expected.
    Strange,
}
