//! The rclinc daemon and its command line.
//!
//! This crate wires the engine, the network and the clipboard together and
//! keeps files. Rules about what is synchronised live in `rclinc-core`.
#![forbid(unsafe_code)]

pub mod background;
mod changes;
pub mod cli;
mod config;
pub mod control;
mod daemon;
mod data_dir;
mod doctor;
mod events;
mod images;
mod json;
pub mod logging;
mod menu;
mod notices;
mod pick;
mod repetition;
mod report;
mod reset;
mod rotation;
mod service;
mod subscribers;
mod update;
mod versions;

pub use config::Config;
pub use daemon::{ClipboardFactory, Daemon, DaemonSetup};
pub use data_dir::DataDir;
pub use repetition::Repetitions;
