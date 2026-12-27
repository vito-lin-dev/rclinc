//! Talks to a running daemon over its local control channel.
//!
//! The command line and the graphical interface both use this crate, so they cannot
//! disagree about what the daemon says. It has no rules of its own about what is
//! synchronised.
#![forbid(unsafe_code)]

#[cfg(feature = "connection")]
mod client;
#[cfg(feature = "connection")]
mod connection;
mod protocol;
mod report;

#[cfg(feature = "connection")]
pub use client::{Client, ClientError, Subscription};
#[cfg(feature = "connection")]
pub use connection::{Connection, ConnectionError};
pub use protocol::{
    CONTROL_VERSION, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Request, Response, TIMEOUT, Topic,
};
pub use report::{
    ClipboardReport, DeviceLabel, Diagnosis, EventKind, ExtensionReport, GroupReport,
    HistoryReport, JoinProblem, LoggedEvent, NotifyReport, PairingReport, PathReport, PeerReport,
    RelayReport, StatusReport,
};
