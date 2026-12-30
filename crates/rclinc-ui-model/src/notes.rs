//! Events in words, on the page and as notifications.

use rclinc_client::{DeviceLabel, EventKind};
use rclinc_core::{DeviceId, VersionGap};

use crate::text::{Language, Text};

/// A device as people can recognise it. Its name is only a claim, so the beginning of the id
/// is always there.
pub(crate) fn device(id: DeviceId, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{name} ({})", id.short()),
        None => id.short(),
    }
}

fn label(label: &DeviceLabel) -> String {
    device(label.id, label.name.as_ref().map(|name| name.as_str()))
}

/// One sentence about an event.
pub(crate) fn event(language: Language, kind: &EventKind) -> String {
    let about = |text, device: &DeviceLabel| language.fill(text, &[("device", &label(device))]);
    let both = |text, device: &DeviceLabel, by: &DeviceLabel| {
        language.fill(text, &[("device", &label(device)), ("by", &label(by))])
    };
    match kind {
        EventKind::DeviceJoined {
            device,
            introducer,
            introducer_revoked: true,
        } => both(Text::EventAddedByRemoved, device, introducer),
        EventKind::DeviceJoined {
            device, introducer, ..
        } => both(Text::EventAdded, device, introducer),
        EventKind::DeviceRevoked { device, issuer } => both(Text::EventRemoved, device, issuer),
        EventKind::ThisDeviceJoined => language.text(Text::EventThisAdded).to_owned(),
        EventKind::ThisDeviceRevoked => language.text(Text::EventThisRemoved).to_owned(),
        EventKind::StrangerRefused { device } => about(Text::EventStranger, device),
        EventKind::PairingFailed {
            device,
            wrong_code: true,
        } => about(Text::EventWrongCode, device),
        EventKind::PairingFailed { device, .. } => about(Text::EventPairingFailed, device),
        EventKind::JoinFailed { device } => about(Text::EventJoinFailed, device),
        EventKind::WrongDevice { device, .. } => about(Text::EventWrongDevice, device),
        EventKind::OtherVersion {
            device,
            gap: VersionGap::Newer,
            ..
        } => about(Text::EventNewerVersion, device),
        EventKind::OtherVersion { device, .. } => about(Text::EventOtherVersion, device),
        EventKind::Misbehaved { device } => about(Text::EventMisbehaved, device),
        EventKind::ClockExhausted => language.text(Text::EventExhausted).to_owned(),
        EventKind::ImageTooLarge => language.text(Text::EventLargeImage).to_owned(),
        EventKind::ImageUnavailable => language.text(Text::EventNoImage).to_owned(),
    }
}

/// Title and text of the notification for an event, if there should be one. The same events
/// as those the background service tells about.
///
/// Refused connections are left out on purpose: any stranger on the same network could
/// cause as many as it likes.
pub(crate) fn notification(
    language: Language,
    kind: &EventKind,
    own: Option<DeviceId>,
) -> Option<(String, String)> {
    let title = match kind {
        // There is another event for that, with words of its own.
        EventKind::DeviceRevoked { device, .. } if Some(device.id) == own => return None,
        EventKind::DeviceJoined {
            introducer_revoked: true,
            ..
        } => Text::NoticeAddedByRemoved,
        EventKind::DeviceJoined { .. } => Text::NoticeAdded,
        EventKind::DeviceRevoked { .. } => Text::NoticeRemoved,
        EventKind::ThisDeviceRevoked => {
            let body = language.text(Text::NoticeThisRemovedBody).to_owned();
            return Some((language.text(Text::NoticeThisRemoved).to_owned(), body));
        }
        EventKind::PairingFailed { .. } => Text::NoticePairingFailed,
        // It happens again with every attempt to connect.
        EventKind::OtherVersion {
            is_repeated: false, ..
        } => Text::NoticeOtherVersion,
        _ => return None,
    };
    Some((language.text(title).to_owned(), event(language, kind)))
}

/// Title and text of the one notification for all that were held back.
pub(crate) fn summary(language: Language, count: usize) -> (String, String) {
    let body = match count {
        1 => language.text(Text::NoticeMoreOne).to_owned(),
        _ => language.fill(Text::NoticeMoreMany, &[("count", &count.to_string())]),
    };
    (language.text(Text::NoticeMore).to_owned(), body)
}
