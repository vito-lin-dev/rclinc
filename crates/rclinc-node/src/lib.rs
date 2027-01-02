//! One device of rclinc: the engine, the network, the clipboard and the files, working
//! together inside whatever program starts a [`Node`].
//!
//! The daemon is a node with a control channel for other programs, and on a phone the app
//! itself has one. Rules about what is synchronised live in `rclinc-core`, and how to ask a
//! node for something in `rclinc-client`.
#![forbid(unsafe_code)]

mod changes;
mod config;
mod data_dir;
mod events;
mod images;
pub mod logging;
mod node;
mod notices;
mod repetition;
pub mod report;
mod requests;
mod subscribers;
mod versions;

pub use config::Config;
pub use data_dir::{DataDir, InUse, KeyGuard, KeyLost};
pub use node::{ClipboardFactory, DataSaver, Node, NodeSetup, now};
pub use repetition::Repetitions;
pub use requests::{PendingRequest, Requests};
pub use subscribers::{Queue, Subscribers};
