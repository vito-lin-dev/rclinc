//! Collects what the daemon tells about itself.

use rclinc_client::{
    ClipboardReport, ExtensionReport, GroupReport, HistoryReport, NotifyReport, PathReport,
    PeerReport, StatusReport,
};
use rclinc_clipboard::{Extension, notify::NotifyStatus};
use rclinc_core::{DeviceId, Engine, GroupStatus};
use rclinc_net::{PathKind, PeerPath};

pub(crate) fn notifications(status: NotifyStatus) -> NotifyReport {
    match status {
        NotifyStatus::On => NotifyReport::On,
        NotifyStatus::Off => NotifyReport::Off,
        NotifyStatus::Unsupported => NotifyReport::Unsupported,
        NotifyStatus::Degraded(reason) => NotifyReport::Degraded(reason),
    }
}

pub(crate) fn extension(extension: Extension) -> ExtensionReport {
    match extension {
        Extension::Fits => ExtensionReport::Fits,
        Extension::Older => ExtensionReport::Older,
        Extension::Newer => ExtensionReport::Newer,
    }
}

fn path(path: PeerPath) -> PathReport {
    PathReport {
        relayed: path.kind == PathKind::Relay,
        remote: path.remote,
        rtt: path.rtt,
    }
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
                path_to(*id).map(path)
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
