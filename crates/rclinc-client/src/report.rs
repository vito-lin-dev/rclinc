//! What the daemon tells about itself.

use std::{fmt, net::SocketAddr, time::Duration};

use rclinc_core::{
    ClipText, DeviceId, DeviceName, Direction, ImageData, LamportTs, Pause, VersionGap,
    v2::DeviceKind,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Visitor};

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
    /// Whether images are synchronised as well. Running daemon only.
    pub images: Option<bool>,
}

/// What the daemon knows about its own condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnosis {
    /// Version of the program the daemon runs.
    pub version: String,
    /// Where that program is, if that can be found out.
    pub program: Option<String>,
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
    /// Set if its version of rclinc is the reason why it is not synchronised.
    pub version_gap: Option<VersionGap>,
    /// What it says about itself, while it is online.
    pub about: Option<AboutReport>,
    /// What sort of device it is, while it is online.
    #[serde(default)]
    pub kind: DeviceKind,
}

/// What a connected member says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AboutReport {
    /// The version of the sync protocol in use. The first one knows no images, and nothing else
    /// here either.
    pub protocol: u16,
    /// The version of its rclinc.
    pub version: Option<String>,
    /// Whether it wants to have images.
    pub images: bool,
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
    /// Set if it is an image and not a text.
    pub image: Option<ImageReport>,
}

/// An image in the history. The image itself is never told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageReport {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Where it is.
    pub state: ImageState,
}

/// Where an image is, seen from this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageState {
    /// Here.
    Here,
    /// On its way from another device.
    Fetching {
        /// How much of it has arrived.
        percent: u8,
    },
    /// A connected device should have it.
    Available,
    /// No connected device has it.
    Unavailable,
}

/// Longest side of a [`Thumbnail`] in pixels.
pub const THUMBNAIL_SIDE: u32 = 256;

/// A small picture of an image, made by the daemon. A PNG file with at most [`THUMBNAIL_SIDE`]
/// pixels on each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail(pub ImageData);

impl Serialize for Thumbnail {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0.as_bytes())
    }
}

impl<'de> Deserialize<'de> for Thumbnail {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Bytes;

        impl Visitor<'_> for Bytes {
            type Value = Thumbnail;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the bytes of a PNG file")
            }

            fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Thumbnail, E> {
                Ok(Thumbnail(ImageData::new(bytes.to_vec())))
            }
        }

        deserializer.deserialize_bytes(Bytes)
    }
}

/// An event with the time it was noticed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoggedEvent {
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// Whether the event deserves attention.
    pub warning: bool,
    /// What happened, for people who read English and know the terms.
    pub text: String,
    /// The same for programs.
    pub kind: EventKind,
    /// How many events there were before this one.
    pub number: u64,
}

/// What happened, for programs that have words of their own for it. Never contains clipboard
/// text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    /// A device joined the group. Not used for this device.
    DeviceJoined {
        /// The new device.
        device: DeviceLabel,
        /// Who let it in.
        introducer: DeviceLabel,
        /// Whether that member has been revoked.
        introducer_revoked: bool,
    },
    /// A device was revoked.
    DeviceRevoked {
        /// The revoked device.
        device: DeviceLabel,
        /// Who revoked it.
        issuer: DeviceLabel,
    },
    /// This device joined the group.
    ThisDeviceJoined,
    /// This device was revoked. Comes after a [`EventKind::DeviceRevoked`] about it.
    ThisDeviceRevoked,
    /// A connection from a device outside the group was refused.
    StrangerRefused {
        /// That device.
        device: DeviceLabel,
    },
    /// Pairing with a one-time code failed. The code is void.
    PairingFailed {
        /// The device at the other end.
        device: DeviceLabel,
        /// Whether the code was wrong, as far as that can be told.
        wrong_code: bool,
    },
    /// Joining a group failed after the code was accepted.
    JoinFailed {
        /// The member that was contacted.
        device: DeviceLabel,
    },
    /// Another device answered at the address that was set for a member.
    WrongDevice {
        /// The member.
        device: DeviceLabel,
        /// The address.
        address: SocketAddr,
    },
    /// A member uses a version of rclinc that does not go together with this one.
    OtherVersion {
        /// The member.
        device: DeviceLabel,
        /// What is known about its version.
        gap: VersionGap,
        /// Whether the user has been told about this device within the last day.
        is_repeated: bool,
    },
    /// A member sent something wrong, which was dropped.
    Misbehaved {
        /// The member.
        device: DeviceLabel,
    },
    /// The logical clock cannot advance any more, so nothing can be shared.
    ClockExhausted,
    /// An image copied here is too large and stays here.
    ImageTooLarge,
    /// No connected device could send an image.
    ImageUnavailable,
}

/// A device in an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceLabel {
    /// Its id.
    pub id: DeviceId,
    /// Its name, if it is or was a member. The name is only a claim, so never show it alone.
    pub name: Option<DeviceName>,
}

/// Why the last attempt to pair by entering a code has failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinProblem {
    /// The search found no other device on the local network.
    NobodyFound,
    /// It found devices, but could not connect to any.
    NobodyReachable,
    /// It reached devices, but none of them accepts a code.
    NobodyOpen,
    /// The search is turned off.
    NoDiscovery,
    /// The given device does not answer.
    Unreachable,
    /// Another device answers at the given address.
    WrongDevice,
    /// The given device does not accept a code at the moment.
    NotOpen,
    /// The code was wrong.
    WrongCode,
    /// The connection broke or the other device did not follow the protocol.
    Interrupted,
    /// The code was right, but the group does not accept this device.
    Refused,
    /// Something about this device: it is in a group already, was revoked, or is still
    /// trying.
    NotPossible,
}
