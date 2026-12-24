//! Networking of rclinc: the iroh endpoint, the membership gate and the
//! connections to the other members.
//!
//! [`Network`] keeps one connection to every allowed device and turns it into
//! a stream of [`NetEvent`]s. It decides nothing about content; that is the
//! job of `rclinc-core`.
#![forbid(unsafe_code)]

mod config;
mod connection;
mod gate;
mod network;
mod pairing;
mod registry;

pub use config::{NetConfig, NetError, RelayChoice};
pub use iroh::{EndpointAddr, RelayUrl, address_lookup::memory::MemoryLookup};
pub use network::{NetEvent, Network, Peers, generate_key};
pub use pairing::JoinError;
