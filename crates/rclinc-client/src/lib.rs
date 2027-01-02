//! Talks to a running daemon over its local control channel, or to a node in the same process.
//!
//! The command line and the graphical interface both use this crate, so they cannot
//! disagree about what the daemon says. It has no rules of its own about what is
//! synchronised.
#![forbid(unsafe_code)]

/// The version of rclinc and the commit it was built from, such as `0.1.0 (0123abc)`. Without
/// the commit if that was unknown. All crates and the graphical interface have the same.
pub const VERSION: &str = env!("RCLINC_VERSION");

/// The commit alone, or `unknown`.
pub const COMMIT: &str = env!("RCLINC_COMMIT");

#[cfg(feature = "connection")]
mod client;
#[cfg(feature = "connection")]
mod connection;
#[cfg(feature = "connection")]
mod local;
mod protocol;
mod report;

#[cfg(feature = "connection")]
pub use client::{Client, ClientError, Copied, Subscription};
#[cfg(feature = "connection")]
pub use connection::{Connection, ConnectionError};
#[cfg(feature = "connection")]
pub use local::{Answer, LocalNode, Topics};
pub use protocol::{
    CONTROL_VERSION, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response, TIMEOUT, Topic,
};
pub use report::{
    AboutReport, ClipboardReport, DeviceLabel, Diagnosis, EventKind, ExtensionReport, GroupReport,
    HistoryReport, ImageReport, ImageState, JoinProblem, LoggedEvent, NotifyReport, PairingReport,
    PathReport, PeerReport, RelayReport, StatusReport, THUMBNAIL_SIDE, Thumbnail,
};
