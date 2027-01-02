//! Collects what the daemon tells about itself.

use rclinc_client::{
    AboutReport, ClipboardReport, DeviceLabel, EventKind, ExtensionReport, GroupReport,
    HistoryReport, ImageReport, ImageState, JoinProblem, NotifyReport, PathReport, PeerReport,
    StatusReport,
};
use rclinc_clipboard::{Extension, notify::NotifyStatus};
use rclinc_core::{
    About, DeviceId, Engine, Event, GroupStatus, PairingError,
    v2::{self, Capabilities},
};
use rclinc_net::{JoinError, PathKind, PeerPath};

use crate::images::Images;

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

pub(crate) fn path(path: PeerPath) -> PathReport {
    PathReport {
        relayed: path.kind == PathKind::Relay,
        remote: path.remote,
        rtt: path.rtt,
    }
}

/// Turns an event into words of this crate. `is_repeated` tells whether the user has heard about
/// the same thing lately.
pub(crate) fn event(event: &Event, engine: &Engine, is_repeated: bool) -> EventKind {
    let label = |id: &DeviceId| DeviceLabel {
        id: *id,
        name: engine.membership().joined(id).map(|it| it.name.clone()),
    };
    match event {
        Event::DeviceJoined { device, .. } if *device == engine.id() => EventKind::ThisDeviceJoined,
        Event::DeviceJoined {
            device,
            introducer,
            introducer_revoked,
            ..
        } => EventKind::DeviceJoined {
            device: label(device),
            introducer: label(introducer),
            introducer_revoked: *introducer_revoked,
        },
        Event::DeviceRevoked { device, issuer } => EventKind::DeviceRevoked {
            device: label(device),
            issuer: label(issuer),
        },
        Event::LocalDeviceRevoked => EventKind::ThisDeviceRevoked,
        Event::NonMemberRejected { device } => EventKind::StrangerRefused {
            device: label(device),
        },
        Event::PairingFailed { device, error } => EventKind::PairingFailed {
            device: label(device),
            wrong_code: *error == PairingError::WrongCode,
        },
        Event::JoinFailed { peer, .. } => EventKind::JoinFailed {
            device: label(peer),
        },
        Event::WrongDevice { device, address } => EventKind::WrongDevice {
            device: label(device),
            address: *address,
        },
        Event::OtherVersion { peer, gap, .. } => EventKind::OtherVersion {
            device: label(peer),
            gap: *gap,
            is_repeated,
        },
        Event::MembershipRefused { peer, .. }
        | Event::RecordsDropped { peer, .. }
        | Event::ItemDropped { peer, .. }
        | Event::ImageRefused { peer, .. }
        | Event::ProtocolViolation { peer, .. } => EventKind::Misbehaved {
            device: label(peer),
        },
        Event::ClockExhausted => EventKind::ClockExhausted,
        Event::ImageTooLarge => EventKind::ImageTooLarge,
        Event::ImageUnavailable => EventKind::ImageUnavailable,
    }
}

pub(crate) fn join_problem(error: &JoinError) -> JoinProblem {
    match error {
        JoinError::NobodyFound => JoinProblem::NobodyFound,
        JoinError::NobodyReachable { .. } => JoinProblem::NobodyReachable,
        JoinError::NobodyOpen { .. } => JoinProblem::NobodyOpen,
        JoinError::NoDiscovery => JoinProblem::NoDiscovery,
        JoinError::Unreachable => JoinProblem::Unreachable,
        JoinError::WrongDevice => JoinProblem::WrongDevice,
        JoinError::NotOpen => JoinProblem::NotOpen,
        JoinError::Failed(PairingError::WrongCode) => JoinProblem::WrongCode,
        JoinError::Failed(PairingError::Refused) => JoinProblem::Refused,
        JoinError::Failed(
            PairingError::Malformed | PairingError::Interrupted | PairingError::WindowClosed,
        ) => JoinProblem::Interrupted,
    }
}

/// Describes the engine.
pub fn status(engine: &Engine, clipboard: Option<ClipboardReport>) -> StatusReport {
    let mut peers = peers(engine);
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
        // Without a clipboard, there is no daemon.
        images: clipboard.is_some().then(|| engine.syncs_images()),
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

/// Lists the members. How they are connected is not known here.
pub fn peers(engine: &Engine) -> Vec<PeerReport> {
    let membership = engine.membership();
    membership
        .members()
        .map(|(id, member)| PeerReport {
            id: *id,
            name: member.name.clone(),
            introducer: member.introducer,
            introducer_revoked: membership.is_revoked(&member.introducer),
            online: (*id != engine.id()).then(|| engine.is_synced_with(id)),
            path: None,
            address: engine.address_of(id),
            version_gap: None,
            about: engine.about(id).map(about),
            kind: engine.about(id).map(|about| about.kind).unwrap_or_default(),
        })
        .collect()
}

fn about(about: &About) -> AboutReport {
    let version = about.app.as_str();
    AboutReport {
        protocol: about.protocol,
        version: (!version.is_empty()).then(|| version.to_owned()),
        images: about.capabilities.contains(Capabilities::RECEIVES_IMAGES),
    }
}

/// Where the image of an item is.
pub(crate) fn image_state(item: &v2::Item, engine: &Engine, images: &Images) -> ImageState {
    match engine.image_state(item.hash) {
        rclinc_core::ImageState::Here => ImageState::Here,
        rclinc_core::ImageState::Fetching => ImageState::Fetching {
            percent: images.percent(item.hash),
        },
        rclinc_core::ImageState::Available => ImageState::Available,
        rclinc_core::ImageState::Unavailable => ImageState::Unavailable,
    }
}

/// Length of what was copied, in bytes.
pub(crate) fn length(item: &v2::Item) -> usize {
    match &item.content {
        v2::Content::Text(text) => text.len(),
        v2::Content::Image(image) => usize::try_from(image.bytes).unwrap_or(usize::MAX),
    }
}

/// Lists the history, newest first.
pub(crate) fn history(engine: &Engine, images: &Images, show: bool) -> Vec<HistoryReport> {
    let origin = |id: &DeviceId| {
        let member = engine.membership().joined(id);
        member.map_or_else(|| id.short(), |member| member.name.to_string())
    };
    let items = engine.history().items().iter();
    items
        .map(|item| HistoryReport {
            ts: item.ts,
            origin: origin(&item.origin),
            length: length(item),
            hash: item.hash.short(),
            text: item.as_text().filter(|_| show).cloned(),
            image: item.as_image().map(|image| ImageReport {
                width: image.width,
                height: image.height,
                state: image_state(item, engine, images),
            }),
        })
        .collect()
}
