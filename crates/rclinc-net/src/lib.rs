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
mod images;
mod network;
mod pairing;
mod path;
mod publishing;
mod registry;
#[cfg(test)]
mod relay_test;
mod system;

// Lets the helpers in `tests/support` serve the unit tests as well.
#[cfg(test)]
extern crate self as rclinc_net;

pub use config::{NetConfig, NetError, RelayChoice};
pub use images::Progress;
pub use iroh::{EndpointAddr, RelayUrl, address_lookup::memory::MemoryLookup};
pub use network::{NetEvent, Network, Peers, generate_key};
pub use pairing::JoinError;
pub use path::{PathKind, PeerPath};
pub use publishing::PublicDns;
pub use registry::Events;
pub use system::SystemNetwork;
