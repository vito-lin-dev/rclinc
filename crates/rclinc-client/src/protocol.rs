//! What travels over the control channel.
//!
//! A connection begins with both sides saying which version they speak. Then it carries one
//! request and one response, framed like the messages of the sync protocol. Only after
//! [`Request::Subscribe`] does it stay open.

use std::{net::SocketAddr, time::Duration};

use rclinc_core::{Command, DeviceId, DeviceName, Invitation, PairingCode, PeerAddr, Selection};
use serde::{Deserialize, Serialize};

use crate::report::{
    Diagnosis, HistoryReport, JoinProblem, LoggedEvent, PairingReport, PeerReport, StatusReport,
    Thumbnail,
};

/// Goes up whenever a request, an answer or a [`Topic`] changes in any way, because their
/// encoding does not describe itself. After that, [`crate::Client::stop_older`] has to learn how
/// to stop daemons of the version before: on Windows, nothing else can stop the one of a service
/// that is replaced.
///
/// 1 belongs to rclinc 0.1.0, 2 to 0.1.1, which tells about other versions of members, and 3 to
/// 0.2.0, which has images.
pub const CONTROL_VERSION: u16 = 3;

/// Large enough for `push` with a text of the maximum size.
pub const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;

/// Large enough for a full history of texts of the maximum size.
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// How long either side may take for anything that needs no other device.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// What a client can ask for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// The device id.
    Id,
    /// Where the device can be reached.
    Addresses,
    /// General state.
    Status,
    /// The member list.
    Peers,
    /// The history.
    History {
        /// Whether to include the texts.
        show: bool,
    },
    /// Recent events.
    Events,
    /// Change something.
    Command(Command),
    /// Get a pairing code to enter on a new device.
    PairStart,
    /// How the pairing started last is going.
    PairStatus,
    /// Make the pairing code void.
    PairStop,
    /// Enter a pairing code shown by a member.
    PairJoin {
        /// The code.
        code: PairingCode,
        /// The member; searched on the local network if absent.
        peer: Option<PeerAddr>,
        /// New name for this device, if it should change.
        name: Option<DeviceName>,
    },
    /// Join through a member that has shown all of this as a QR code. Its addresses are only used
    /// for this, and not kept.
    Accept {
        /// What the user has scanned and agreed to.
        invitation: Invitation,
        /// New name for this device, if it should change.
        name: Option<DeviceName>,
    },
    /// Why the last [`Request::PairJoin`] has failed, for programs.
    JoinProblem,
    /// End the daemon.
    Stop,
    /// Everything `rclinc doctor` wants to know.
    Diagnose,
    /// Be told from now on when something changes. After [`Response::Subscribed`], the daemon
    /// only sends a [`Topic`] now and then, until either side ends the connection.
    Subscribe {
        /// Whether the client shows notifications about events. The daemon shows none as long
        /// as there is such a client (D59).
        notifies: bool,
    },
    /// The client could not show a notification. The daemon shows those from this event on,
    /// also if clients have said that they would.
    TakeOverNotices {
        /// The number of the first event the user has not been told about.
        event: u64,
    },
    /// A small picture of an image in the history.
    Thumbnail(Selection),
}

impl Request {
    /// How long the daemon may take to answer.
    pub fn patience(&self) -> Duration {
        match self {
            // Includes the search for the other device.
            Self::PairJoin { .. } | Self::Accept { .. } => Duration::from_secs(60),
            _ => TIMEOUT,
        }
    }
}

/// What the daemon answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    /// Answer to [`Request::Id`].
    Id(DeviceId),
    /// Answer to [`Request::Addresses`].
    Addresses {
        /// The device id.
        device: DeviceId,
        /// Where it can be reached, as far as it knows.
        addresses: Vec<SocketAddr>,
    },
    /// Answer to [`Request::Status`].
    Status(Box<StatusReport>),
    /// Answer to [`Request::Peers`].
    Peers(Vec<PeerReport>),
    /// Answer to [`Request::History`].
    History(Vec<HistoryReport>),
    /// Answer to [`Request::Events`].
    Events(Vec<LoggedEvent>),
    /// Answer to [`Request::PairStart`].
    PairingCode(PairingCode),
    /// Answer to [`Request::PairStatus`].
    Pairing(PairingReport),
    /// Answer to [`Request::JoinProblem`]: nothing if there was no attempt or it worked.
    JoinProblem(Option<JoinProblem>),
    /// Answer to [`Request::PairJoin`] and [`Request::Accept`]: joining through this member.
    Paired(DeviceId),
    /// A text of the history is in the clipboard again.
    Copied {
        /// Its length in bytes.
        length: usize,
        /// First hex digits of its hash.
        hash: String,
    },
    /// The image that is to be in the clipboard again is not on this device. It comes from
    /// another one now and goes into the clipboard then. Until that is done or has failed, the
    /// history says [`crate::ImageState::Fetching`].
    Fetching {
        /// Its length in bytes.
        length: usize,
        /// First hex digits of its hash.
        hash: String,
    },
    /// Answer to [`Request::Diagnose`].
    Diagnosis(Box<Diagnosis>),
    /// Answer to [`Request::Subscribe`].
    Subscribed {
        /// How many events there have been. Notifications about those before are the
        /// business of the daemon.
        events: u64,
    },
    /// Answer to [`Request::Thumbnail`]: nothing if the image is not on this device, or if the
    /// entry is a text.
    Thumbnail(Option<Thumbnail>),
    /// The command was carried out.
    Done,
    /// The request failed for the given reason.
    Failed(String),
}

/// What has changed. Never says how: whoever wants to know that asks. So no clipboard text
/// leaves the daemon unless somebody asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Topic {
    /// The entries of the history, or where the images of some of them are.
    History,
    /// The members, how they are connected, or the relation to the group.
    Devices,
    /// A pause or the direction.
    Sync,
    /// The state of the clipboard backend.
    Clipboard,
    /// There is a new event in the log.
    Events,
    /// How the pairing is going that this device has started.
    Pairing,
}
