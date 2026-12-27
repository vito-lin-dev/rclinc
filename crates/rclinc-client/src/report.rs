//! What the daemon tells about itself.

use std::{net::SocketAddr, time::Duration};

use rclinc_core::{ClipText, DeviceId, DeviceName, Direction, LamportTs, Pause};
use serde::{Deserialize, Serialize};

/// Answer to `rclinc status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusReport {
    /// Id of the device.
    pub id: DeviceId,
    /// Name of the device.
    pub name: DeviceName,
    /// Relation to a group.
    pub group: GroupReport,
    /// Running daemon only.
    pub clipboard: Option<ClipboardReport>,
    /// Running daemon only.
    pub notifications: Option<NotifyReport>,
    /// Number of members including this device.
    pub members: usize,
    /// Number of members this device is synchronised with right now.
    pub online: usize,
    /// The other members.
    pub peers: Vec<PeerReport>,
    /// Entries in the history.
    pub history: usize,
    /// Clipboard changes dropped because they were sensitive.
    pub dropped_sensitive: u64,
    /// Clipboard changes dropped because they were too large.
    pub dropped_too_large: u64,
    /// Clipboard changes dropped because the logical clock is used up.
    pub dropped_clock_exhausted: u64,
    /// Texts synchronised by a backend that cannot recognise sensitive ones.
    pub unknown_sensitivity: u64,
    /// Clipboard changes not looked at because of a pause or the direction.
    pub ignored: u64,
    /// Which way texts travel while there is no pause.
    pub direction: Direction,
    /// The pause in progress.
    pub pause: Option<Pause>,
    /// Whether a public service that is turned on cannot be reached.
    pub public_blocked: bool,
}

/// What the daemon knows about its own condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnosis {
    /// Version of the program the daemon runs.
    pub version: String,
    /// The same as for `rclinc status`.
    pub status: StatusReport,
    /// Where this device can be reached.
    pub addresses: Vec<SocketAddr>,
    /// Whether it looks for devices on the local network.
    pub mdns: bool,
    /// Whether it uses the public DNS service.
    pub dns: bool,
    /// Whether it could register there, if that is known.
    pub dns_reached: Option<bool>,
    /// Whether it may use relays.
    pub relay: bool,
    /// The relays in use.
    pub relays: Vec<RelayReport>,
    /// Whether the extension of the desktop fits, if one is needed.
    pub extension: Option<ExtensionReport>,
    /// The logical clock.
    pub counter: u64,
}

/// How the extension for GNOME Shell compares to the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtensionReport {
    /// Both know the same interface.
    Fits,
    /// The extension is older.
    Older,
    /// The extension is newer.
    Newer,
}

/// A relay this device can be reached through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayReport {
    /// Its address.
    pub url: String,
    /// Whether there is a connection to it.
    pub connected: bool,
}

/// Relation of the device to a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupReport {
    /// Not part of a group.
    None,
    /// Waiting to be let in by a member.
    Joining(DeviceId),
    /// Member of a group.
    Member,
    /// Revoked.
    Revoked,
}

/// Answer to a question about a pairing code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingReport {
    /// Nobody has used the code yet.
    Waiting,
    /// The device is a member now.
    Paired {
        /// The device.
        device: DeviceId,
        /// Its name.
        name: DeviceName,
    },
    /// Somebody used up the code without success.
    Failed(String),
    /// The code is no longer valid.
    Expired,
}

/// State of the clipboard backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardReport {
    /// Name of the backend.
    pub backend: String,
    /// Why it works only partially, if it does.
    pub degraded: Option<String>,
}

/// Whether notifications reach the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotifyReport {
    /// As far as the daemon knows.
    On,
    /// Turned off in the settings.
    Off,
    /// Not on this system.
    Unsupported,
    /// The last one failed for this reason.
    Degraded(String),
}

/// One line of `rclinc peers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerReport {
    /// Id of the member.
    pub id: DeviceId,
    /// Its name.
    pub name: DeviceName,
    /// Who introduced it.
    pub introducer: DeviceId,
    /// Whether the introducer has been revoked since.
    pub introducer_revoked: bool,
    /// Whether it is synchronised right now. `None` for the device itself.
    pub online: Option<bool>,
    /// How data travels to it, while it is online.
    pub path: Option<PathReport>,
    /// Where the user says it is.
    pub address: Option<SocketAddr>,
}

/// How data travels to a member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathReport {
    /// Through a relay instead of directly.
    pub relayed: bool,
    /// Address and port of the member, or the host name of the relay.
    pub remote: String,
    /// Estimated time to the member and back.
    pub rtt: Duration,
}

/// One line of `rclinc history`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryReport {
    /// Timestamp of the entry.
    pub ts: LamportTs,
    /// Name of the device it was copied on.
    pub origin: String,
    /// Length in bytes.
    pub length: usize,
    /// First hex digits of the hash.
    pub hash: String,
    /// The text, only if it was asked for.
    pub text: Option<ClipText>,
}

/// An event with the time it was noticed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoggedEvent {
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// Whether the event deserves attention.
    pub warning: bool,
    /// What happened.
    pub text: String,
}
