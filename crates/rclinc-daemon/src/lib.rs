//! The rclinc daemon and its command line.
//!
//! This crate lets other programs of the user ask a node, which `rclinc-node` has. Rules about
//! what is synchronised live in `rclinc-core`.
#![forbid(unsafe_code)]

pub mod background;
pub mod cli;
pub mod control;
mod daemon;
mod doctor;
mod json;
mod menu;
mod offline;
mod pick;
mod reset;
mod rotation;
mod service;
mod update;

pub use daemon::{Daemon, DaemonSetup};
pub use rclinc_node::{ClipboardFactory, Config, DataDir, Repetitions, logging};
