//! Finds out what has changed, for those who want to be told.
//!
//! Comparing the whole state is simpler than remembering to announce something wherever it
//! may change, and also notices what changes by itself, such as the path of a connection.

use rclinc_client::{GroupReport, ImageState, PairingReport, PeerReport, Topic};
use rclinc_clipboard::BackendStatus;
use rclinc_core::{DeviceName, Direction, LamportTs, Pause};

/// Everything somebody may want to know about, as it was at some moment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Snapshot {
    /// The timestamps tell the entries apart. Those with images also tell where these are.
    pub(crate) history: Vec<(LamportTs, Option<ImageState>)>,
    pub(crate) devices: Devices,
    pub(crate) sync: Sharing,
    pub(crate) clipboard: BackendStatus,
    /// How many events there were so far.
    pub(crate) events: u64,
    pub(crate) pairing: Option<PairingReport>,
}

/// What is shared, and what was not.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sharing {
    pub(crate) direction: Direction,
    pub(crate) pause: Option<Pause>,
    pub(crate) dropped: [u64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Devices {
    pub(crate) name: DeviceName,
    pub(crate) group: GroupReport,
    pub(crate) peers: Vec<PeerReport>,
    pub(crate) public_blocked: bool,
}

impl Snapshot {
    /// What is different now.
    pub(crate) fn changes(&self, now: &Self) -> impl Iterator<Item = Topic> + use<> {
        // Fails to compile if something is added and forgotten here.
        let Self {
            history,
            devices,
            sync,
            clipboard,
            events,
            pairing,
        } = self;
        [
            (Topic::History, *history != now.history),
            (Topic::Devices, *devices != now.devices),
            (Topic::Sync, *sync != now.sync),
            (Topic::Clipboard, *clipboard != now.clipboard),
            (Topic::Events, *events != now.events),
            (Topic::Pairing, *pairing != now.pairing),
        ]
        .into_iter()
        .filter_map(|(topic, changed)| changed.then_some(topic))
    }
}
