//! What the daemon tells the command line about itself.

use std::{net::SocketAddr, time::Duration};

use rclinc_clipboard::{Extension, notify::NotifyStatus};
use rclinc_core::{
    ClipText, DeviceId, DeviceName, Direction, Engine, GroupStatus, LamportTs, Pause,
};
use rclinc_net::{PathKind, PeerPath};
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
    pub extension: Option<Extension>,
    /// The logical clock.
    pub counter: u64,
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

impl From<NotifyStatus> for NotifyReport {
    fn from(status: NotifyStatus) -> Self {
        match status {
            NotifyStatus::On => Self::On,
            NotifyStatus::Off => Self::Off,
            NotifyStatus::Unsupported => Self::Unsupported,
            NotifyStatus::Degraded(reason) => Self::Degraded(reason),
        }
    }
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

impl From<PeerPath> for PathReport {
    fn from(path: PeerPath) -> Self {
        Self {
            relayed: path.kind == PathKind::Relay,
            remote: path.remote,
            rtt: path.rtt,
        }
    }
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

/// Describes the engine. `path_to` knows how data travels to a member.
pub(crate) fn status(
    engine: &Engine,
    clipboard: Option<ClipboardReport>,
    path_to: impl Fn(DeviceId) -> Option<PeerPath>,
) -> StatusReport {
    let mut peers = peers(engine, path_to);
    let members = peers.len();
    peers.retain(|peer| peer.online.is_some());
    let counters = engine.counters();
    StatusReport {
        notifications: None,
        id: engine.id(),
        name: engine.name().clone(),
        group: match engine.status() {
            GroupStatus::Member => GroupReport::Member,
            GroupStatus::Revoked => GroupReport::Revoked,
            GroupStatus::Uninitialized { joining: None } => GroupReport::None,
            GroupStatus::Uninitialized {
                joining: Some(peer),
            } => GroupReport::Joining(peer),
        },
        clipboard,
        members,
        online: peers.iter().filter(|p| p.online == Some(true)).count(),
        peers,
        history: engine.history().items().len(),
        dropped_sensitive: counters.sensitive,
        dropped_too_large: counters.too_large,
        dropped_clock_exhausted: counters.clock_exhausted,
        unknown_sensitivity: counters.unknown_sensitivity,
        ignored: counters.ignored,
        direction: engine.direction(),
        pause: engine.pause(),
        public_blocked: false,
    }
}

/// Lists the members.
pub(crate) fn peers(
    engine: &Engine,
    path_to: impl Fn(DeviceId) -> Option<PeerPath>,
) -> Vec<PeerReport> {
    let membership = engine.membership();
    membership
        .members()
        .map(|(id, member)| PeerReport {
            id: *id,
            name: member.name.clone(),
            introducer: member.introducer,
            introducer_revoked: membership.is_revoked(&member.introducer),
            online: (*id != engine.id()).then(|| engine.is_synced_with(id)),
            path: if engine.is_synced_with(id) {
                path_to(*id).map(PathReport::from)
            } else {
                None
            },
            address: engine.address_of(id),
        })
        .collect()
}

/// Lists the history, newest first.
pub(crate) fn history(engine: &Engine, show: bool) -> Vec<HistoryReport> {
    let origin = |id: &DeviceId| {
        let member = engine.membership().joined(id);
        member.map_or_else(|| id.short(), |member| member.name.to_string())
    };
    let items = engine.history().items().iter();
    items
        .map(|item| HistoryReport {
            ts: item.ts,
            origin: origin(&item.origin),
            length: item.text.len(),
            hash: item.hash.short(),
            text: show.then(|| item.text.clone()),
        })
        .collect()
}
