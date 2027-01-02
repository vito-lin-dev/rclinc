//! Pure synchronisation logic of rclinc.
//!
//! This crate performs no I/O and knows neither the network, the clipboard,
//! the file system nor the time of day. Everything it needs is passed in, and
//! everything it wants done is returned.
#![forbid(unsafe_code)]

mod address;
mod clock;
pub mod codec;
mod connection;
mod device;
mod direction;
pub mod display;
mod engine;
mod event;
mod hex;
mod history;
mod image;
mod images;
mod invitation;
mod item;
mod limiter;
mod membership;
mod message;
mod pairing;
mod record;
pub mod v2;

pub use address::{ParseAddressError, ParsePeerAddrError, PeerAddr, parse_address};
pub use clock::{ClockExhausted, LamportClock, LamportTs};
pub use connection::{CONNECT_TIMEOUT, Keep, MAX_RETRY_DELAY, choose_connection, retry_delay};
pub use device::{DeviceId, DeviceKey, DeviceName, MAX_NAME_BYTES, NameError, ParseDeviceIdError};
pub use direction::{Direction, Pause};
pub use engine::{
    About, Action, Command, CommandError, Counters, Engine, GroupStatus, Input, PersistentState,
    Selection,
};
pub use event::{Event, Severity, VersionGap};
pub use history::{Entry, HISTORY_LEN, History, merge_items};
pub use image::{
    Image, ImageData, ImageFormat, ImageInfo, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE,
};
pub use images::{FetchError, ImageState, MAX_RELAYED_BYTES, MAX_STORED_BYTES};
pub use invitation::{Invitation, ParseInvitationError};
pub use item::{
    ClipText, ContentHash, HashPrefix, Item, ItemError, MAX_TEXT_BYTES, ParseHashPrefixError,
    Refusal, Sensitivity, check_local_text,
};
pub use limiter::Limiter;
pub use membership::{
    MAX_RECORDS, Member, Membership, MembershipChange, MembershipError, Revocation,
};
pub use message::{ByeReason, Hello, MembershipDigest, Message, PROTOCOL_VERSION, SYNC_ALPN};
pub use pairing::{
    Confirmation, MAX_PAIRING_FRAME_BYTES, Newcomer, PAIR_ALPN, PAIRING_WINDOW, PairingCode,
    PairingError, PairingMessage, PairingWindow, ParsePairingCodeError,
};
pub use record::{Record, Statement};
