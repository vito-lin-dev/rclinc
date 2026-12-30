//! The second version of the sync protocol, `rclinc/sync/2`.
//!
//! It differs from the first one in what a device says about itself and in what an item may be.
//! The engine works with these types for both versions. Messages of the first one, which
//! [`Message`](crate::Message) describes and which never changes, are converted at its edge.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::{
    ByeReason, ClipText, ContentHash, DeviceId, DeviceName, HISTORY_LEN, Image, ImageInfo,
    ItemError, LamportTs, MAX_TEXT_BYTES, MembershipDigest, Record,
    codec::{FrameError, MAX_FRAME_BYTES, decode_payload, encode_frame},
    history::Entry,
    membership::MAX_RECORDS,
};

/// ALPN of this version.
pub const SYNC_ALPN: &[u8] = b"rclinc/sync/2";

/// Version announced in [`Hello`].
pub const PROTOCOL_VERSION: u16 = 2;

/// Longest name of a program version, in bytes.
pub const MAX_APP_BYTES: usize = 32;

/// What a device can do, as a set of bits. Unknown bits are kept and mean nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Capabilities(u64);

impl Capabilities {
    /// Nothing special.
    pub const NONE: Self = Self(0);
    /// It wants to hear about images.
    pub const RECEIVES_IMAGES: Self = Self(1);

    /// A set from its bits.
    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    /// Whether everything in `other` is in this set as well.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// What sort of device it is, only for showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum DeviceKind {
    /// Something else, or something that only a later version knows.
    #[default]
    Other,
    /// A computer.
    Desktop,
    /// A phone.
    Phone,
    /// A tablet.
    Tablet,
}

impl From<u8> for DeviceKind {
    fn from(number: u8) -> Self {
        match number {
            1 => Self::Desktop,
            2 => Self::Phone,
            3 => Self::Tablet,
            _ => Self::Other,
        }
    }
}

impl From<DeviceKind> for u8 {
    fn from(kind: DeviceKind) -> Self {
        match kind {
            DeviceKind::Other => 0,
            DeviceKind::Desktop => 1,
            DeviceKind::Phone => 2,
            DeviceKind::Tablet => 3,
        }
    }
}

/// The version of the program on a device, only for showing. May be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AppVersion(String);

/// The text cannot be the version of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a program version has at most {MAX_APP_BYTES} visible ASCII characters")]
pub struct AppVersionError;

impl AppVersion {
    /// Accepts visible ASCII characters, so that nothing in it can deceive when it is shown.
    pub fn new(text: impl Into<String>) -> Result<Self, AppVersionError> {
        let text = text.into();
        if text.len() <= MAX_APP_BYTES && text.bytes().all(|byte| byte.is_ascii_graphic()) {
            Ok(Self(text))
        } else {
            Err(AppVersionError)
        }
    }

    /// The version as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for AppVersion {
    type Error = AppVersionError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl From<AppVersion> for String {
    fn from(app: AppVersion) -> Self {
        app.0
    }
}

/// What was copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    /// A text, which is part of the item.
    Text(ClipText),
    /// An image, of which the item only has the description.
    Image(ImageInfo),
}

/// One entry of the shared history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Position in the shared order and unique id.
    pub ts: LamportTs,
    /// The device it was copied on; always equal to `ts.device`.
    pub origin: DeviceId,
    /// Hash of the text or of the image file.
    pub hash: ContentHash,
    /// What was copied.
    pub content: Content,
}

impl Item {
    /// Creates an item for a text copied by `ts.device`.
    pub fn text(ts: LamportTs, text: ClipText) -> Self {
        crate::Item::new(ts, text).into()
    }

    /// Creates an item for an image copied by `ts.device`.
    pub fn image(ts: LamportTs, image: &Image) -> Self {
        Self {
            ts,
            origin: ts.device,
            hash: image.hash(),
            content: Content::Image(image.info()),
        }
    }

    /// The text, if it is one.
    pub fn as_text(&self) -> Option<&ClipText> {
        match &self.content {
            Content::Text(text) => Some(text),
            Content::Image(_) => None,
        }
    }

    /// The description of the image, if it is one.
    pub fn as_image(&self) -> Option<ImageInfo> {
        match &self.content {
            Content::Text(_) => None,
            Content::Image(info) => Some(*info),
        }
    }

    /// Checks everything that can be judged from the item alone. Whether an image fits its
    /// description only shows once it has been fetched.
    pub fn validate(&self) -> Result<(), ItemError> {
        match &self.content {
            Content::Text(text) if text.len() > MAX_TEXT_BYTES => return Err(ItemError::TooLarge),
            Content::Text(_) => {}
            Content::Image(info) => info.check()?,
        }
        if self.origin != self.ts.device {
            return Err(ItemError::OriginMismatch);
        }
        match &self.content {
            Content::Text(text) if self.hash != ContentHash::of(text.as_str()) => {
                Err(ItemError::HashMismatch)
            }
            _ => Ok(()),
        }
    }

    /// The same item for the first version, which knows no images.
    pub fn to_first_version(&self) -> Option<crate::Item> {
        Some(crate::Item {
            ts: self.ts,
            origin: self.origin,
            hash: self.hash,
            text: self.as_text()?.clone(),
        })
    }
}

impl From<crate::Item> for Item {
    fn from(item: crate::Item) -> Self {
        Self {
            ts: item.ts,
            origin: item.origin,
            hash: item.hash,
            content: Content::Text(item.text),
        }
    }
}

impl Entry for Item {
    fn ts(&self) -> LamportTs {
        self.ts
    }

    fn origin(&self) -> DeviceId {
        self.origin
    }

    fn hash(&self) -> ContentHash {
        self.hash
    }

    fn compare(&self, other: &Self) -> Ordering {
        // The hash says everything about a text, but not what is claimed about an image.
        let key = |item: &Self| (item.ts, item.hash, item.as_image());
        key(self).cmp(&key(other))
    }
}

/// First message in each direction, and again after a revocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Always [`PROTOCOL_VERSION`].
    pub version: u16,
    /// Name of the sending device.
    pub name: DeviceName,
    /// Its clock.
    pub counter: u64,
    /// Its clear mark.
    pub cleared_up_to: Option<LamportTs>,
    /// Timestamps of the items it already has.
    pub history: Vec<LamportTs>,
    /// Digest of its membership records.
    pub membership: MembershipDigest,
    /// What it can do.
    pub capabilities: Capabilities,
    /// What sort of device it is.
    pub kind: DeviceKind,
    /// The version of its program.
    pub app: AppVersion,
}

impl From<crate::Hello> for Hello {
    fn from(hello: crate::Hello) -> Self {
        Self {
            version: hello.version,
            name: hello.name,
            counter: hello.counter,
            cleared_up_to: hello.cleared_up_to,
            history: hello.history,
            membership: hello.membership,
            capabilities: Capabilities::NONE,
            kind: DeviceKind::Other,
            app: AppVersion::default(),
        }
    }
}

/// Everything that travels over the main stream of a connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    /// Opens the conversation, or says what is left after a revocation.
    Hello(Hello),
    /// All join and revoke records the sender knows.
    MembershipRecords(Vec<Record>),
    /// Items the receiver was missing according to its `Hello`.
    HistoryItems(Vec<Item>),
    /// A new item.
    ItemPush(Item),
    /// Clears every item at or below `up_to`.
    ClearHistory {
        /// The new clear mark.
        up_to: LamportTs,
    },
    /// Sent before closing the connection.
    Bye {
        /// Why.
        reason: ByeReason,
    },
}

impl Message {
    /// Encodes the message as a complete frame.
    pub fn to_frame(&self) -> Result<Zeroizing<Vec<u8>>, FrameError> {
        encode_frame(self, MAX_FRAME_BYTES)
    }

    /// Decodes a frame payload and enforces the entry limits. Item contents are judged by the
    /// engine, which drops bad items one by one.
    pub fn from_payload(payload: &[u8]) -> Result<Self, FrameError> {
        let message = decode_payload(payload)?;
        let within_limits = match &message {
            Self::Hello(hello) => hello.history.len() <= HISTORY_LEN,
            Self::HistoryItems(items) => items.len() <= HISTORY_LEN,
            Self::MembershipRecords(records) => records.len() <= MAX_RECORDS,
            Self::ItemPush(_) | Self::ClearHistory { .. } | Self::Bye { .. } => true,
        };
        if within_limits {
            Ok(message)
        } else {
            Err(FrameError::TooManyEntries)
        }
    }

    /// Splits items into as few [`Message::HistoryItems`] as fit into frames.
    pub(crate) fn history_batches(items: Vec<Item>) -> Vec<Self> {
        /// Generous upper bound for everything in an item but its text.
        const ITEM_OVERHEAD: usize = 256;
        let mut batches = Vec::new();
        let mut batch: Vec<Item> = Vec::new();
        let mut size = 0;
        for item in items {
            let item_size = item.as_text().map_or(0, ClipText::len) + ITEM_OVERHEAD;
            if !batch.is_empty() && size + item_size > MAX_FRAME_BYTES - ITEM_OVERHEAD {
                batches.push(Self::HistoryItems(std::mem::take(&mut batch)));
                size = 0;
            }
            size += item_size;
            batch.push(item);
        }
        if !batch.is_empty() {
            batches.push(Self::HistoryItems(batch));
        }
        batches
    }

    /// The same message for the first version, or `None` if that has no words for it. Images
    /// must have been left out before: their items are dropped here, but `Hello` cannot tell
    /// which of its timestamps belong to one.
    pub(crate) fn to_first_version(&self) -> Option<crate::Message> {
        Some(match self {
            Self::Hello(hello) => crate::Message::Hello(crate::Hello {
                version: crate::PROTOCOL_VERSION,
                name: hello.name.clone(),
                counter: hello.counter,
                cleared_up_to: hello.cleared_up_to,
                history: hello.history.clone(),
                membership: hello.membership,
            }),
            Self::MembershipRecords(records) => crate::Message::MembershipRecords(records.clone()),
            Self::HistoryItems(items) => {
                let items: Vec<_> = items.iter().filter_map(Item::to_first_version).collect();
                if items.is_empty() {
                    return None;
                }
                crate::Message::HistoryItems(items)
            }
            Self::ItemPush(item) => crate::Message::ItemPush(item.to_first_version()?),
            Self::ClearHistory { up_to } => crate::Message::ClearHistory { up_to: *up_to },
            Self::Bye { reason } => crate::Message::Bye { reason: *reason },
        })
    }
}

impl From<crate::Message> for Message {
    fn from(message: crate::Message) -> Self {
        match message {
            crate::Message::Hello(hello) => Self::Hello(hello.into()),
            crate::Message::MembershipRecords(records) => Self::MembershipRecords(records),
            crate::Message::HistoryItems(items) => {
                Self::HistoryItems(items.into_iter().map(Item::from).collect())
            }
            crate::Message::ItemPush(item) => Self::ItemPush(item.into()),
            crate::Message::ClearHistory { up_to } => Self::ClearHistory { up_to },
            crate::Message::Bye { reason } => Self::Bye { reason },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeviceKey, ImageData, MAX_IMAGE_SIDE, codec::HEADER_BYTES};

    fn key() -> DeviceKey {
        DeviceKey::from_bytes(&[1; 32])
    }

    fn ts(counter: u64) -> LamportTs {
        LamportTs {
            counter,
            device: key().id(),
        }
    }

    fn text(counter: u64, len: usize) -> Item {
        Item::text(ts(counter), ClipText::new("a".repeat(len)))
    }

    fn image(counter: u64) -> Item {
        let data = ImageData::new(vec![7; 300]);
        Item::image(ts(counter), &Image::png(40, 30, data))
    }

    fn name() -> DeviceName {
        DeviceName::new("測試機").unwrap()
    }

    fn hello(entries: u64) -> Hello {
        Hello {
            version: PROTOCOL_VERSION,
            name: name(),
            counter: 9,
            cleared_up_to: Some(ts(1)),
            history: (0..entries).map(ts).collect(),
            membership: [3; 32],
            capabilities: Capabilities::RECEIVES_IMAGES,
            kind: DeviceKind::Desktop,
            app: AppVersion::new("0.2.0").unwrap(),
        }
    }

    fn round_trip(message: &Message) -> Result<Message, FrameError> {
        Message::from_payload(&message.to_frame()?[HEADER_BYTES..])
    }

    fn every_message() -> [Message; 6] {
        [
            Message::Hello(hello(10)),
            Message::MembershipRecords(vec![
                Record::genesis(&key(), name(), ts(1)),
                Record::revoke(&key(), DeviceId::from_bytes([9; 32]), ts(2)),
            ]),
            Message::HistoryItems(vec![text(1, 5), image(2)]),
            Message::ItemPush(text(3, MAX_TEXT_BYTES)),
            Message::ClearHistory { up_to: ts(4) },
            Message::Bye {
                reason: ByeReason::Shutdown,
            },
        ]
    }

    #[test]
    fn every_message_survives_a_round_trip() {
        for message in every_message() {
            assert_eq!(round_trip(&message), Ok(message));
        }
        let push = Message::ItemPush(image(5));
        assert_eq!(round_trip(&push), Ok(push));
    }

    /// The numbers in the bytes are a promise to every other version.
    #[test]
    fn the_new_parts_are_encoded_as_documented() {
        let frame = Message::ItemPush(image(5)).to_frame().unwrap();
        // Image, PNG, 40 and 30 pixels, 300 bytes.
        assert_eq!(frame[HEADER_BYTES], 3, "number of the message");
        assert!(frame.ends_with(&[1, 0, 40, 30, 172, 2]), "{frame:?}");

        let frame = Message::Hello(hello(0)).to_frame().unwrap();
        // Bits, kind, and the version with its length.
        assert!(frame.ends_with(&[1, 1, 5, b'0', b'.', b'2', b'.', b'0']));
    }

    #[test]
    fn unknown_capabilities_and_kinds_are_no_error() {
        let later = Hello {
            capabilities: Capabilities::from_bits(u64::MAX),
            ..hello(0)
        };
        let mut frame = Message::Hello(later).to_frame().unwrap();
        let kind = frame.len() - 7;
        assert_eq!(frame[kind], 1);
        frame[kind] = 200;
        let Ok(Message::Hello(hello)) = Message::from_payload(&frame[HEADER_BYTES..]) else {
            panic!("refused");
        };
        assert_eq!(hello.kind, DeviceKind::Other);
        assert!(hello.capabilities.contains(Capabilities::RECEIVES_IMAGES));

        let other = Capabilities::from_bits(0b110);
        assert!(!other.contains(Capabilities::RECEIVES_IMAGES));
        for kind in 0..=u8::MAX {
            let again = u8::from(DeviceKind::from(kind));
            assert_eq!(again, if kind < 4 { kind } else { 0 });
        }
    }

    #[test]
    fn invariant_s6_lists_over_the_limit_are_refused() {
        let message = Message::Hello(hello(11));
        assert_eq!(round_trip(&message), Err(FrameError::TooManyEntries));
        let items = Message::HistoryItems((0..11).map(image).collect());
        assert_eq!(round_trip(&items), Err(FrameError::TooManyEntries));
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let malformed = Err(FrameError::Malformed);
        assert_eq!(Message::from_payload(&[]), malformed);
        assert_eq!(Message::from_payload(&[6]), malformed, "unknown message");

        for message in every_message() {
            let frame = message.to_frame().unwrap();
            let payload = &frame[HEADER_BYTES..];
            assert_eq!(
                Message::from_payload(&payload[..payload.len() - 1]),
                malformed
            );
            let longer = [payload, &[0]].concat();
            assert_eq!(Message::from_payload(&longer), malformed);
        }

        // Other content than a text or an image, and another format than PNG.
        let frame = Message::ItemPush(image(5)).to_frame().unwrap();
        for position in [frame.len() - 6, frame.len() - 5] {
            let mut payload = frame[HEADER_BYTES..].to_vec();
            payload[position - HEADER_BYTES] = 2;
            assert_eq!(Message::from_payload(&payload), malformed);
        }
    }

    #[test]
    fn a_program_version_is_short_and_visible() {
        for good in ["", "0.2.0", "0.2.0-rc.1", &"9".repeat(MAX_APP_BYTES)] {
            assert!(AppVersion::new(good).is_ok(), "{good}");
        }
        for bad in [
            &"9".repeat(MAX_APP_BYTES + 1),
            "0.2 0",
            "0.2\n",
            "0.2\u{202e}",
        ] {
            assert_eq!(AppVersion::new(bad), Err(AppVersionError), "{bad}");
        }
        // Also if somebody else sends it.
        let mut frame = Message::Hello(hello(0)).to_frame().unwrap();
        *frame.last_mut().unwrap() = b'\n';
        let result = Message::from_payload(&frame[HEADER_BYTES..]);
        assert_eq!(result, Err(FrameError::Malformed));
    }

    #[test]
    fn validation_finds_every_inconsistency() {
        assert_eq!(text(1, MAX_TEXT_BYTES).validate(), Ok(()));
        assert_eq!(image(1).validate(), Ok(()));
        let too_long = text(1, MAX_TEXT_BYTES + 1);
        assert_eq!(too_long.validate(), Err(ItemError::TooLarge));

        let mut wrong_hash = text(1, 1);
        wrong_hash.hash = ContentHash::of("other");
        assert_eq!(wrong_hash.validate(), Err(ItemError::HashMismatch));
        for mut wrong_origin in [text(1, 1), image(1)] {
            wrong_origin.origin = DeviceId::from_bytes([2; 32]);
            assert_eq!(wrong_origin.validate(), Err(ItemError::OriginMismatch));
        }

        let with = |change: fn(&mut ImageInfo)| {
            let mut item = image(1);
            let mut info = item.as_image().unwrap();
            change(&mut info);
            item.content = Content::Image(info);
            item.validate()
        };
        let too_wide = with(|info| info.width = MAX_IMAGE_SIDE + 1);
        assert_eq!(too_wide, Err(ItemError::TooLarge));
        assert_eq!(with(|info| info.height = 0), Err(ItemError::EmptyImage));
    }

    #[test]
    fn a_full_history_of_maximum_items_is_split_into_sendable_frames() {
        let texts = (0..9).map(|n| text(n, MAX_TEXT_BYTES));
        let items: Vec<_> = texts.chain([image(9)]).collect();
        let batches = Message::history_batches(items);
        assert_eq!(batches.len(), 9, "the image goes with the last text");
        assert!(batches.iter().all(|batch| batch.to_frame().is_ok()));
        assert_eq!(
            Message::history_batches((0..10).map(image).collect()).len(),
            1
        );
        assert!(Message::history_batches(Vec::new()).is_empty());
    }

    #[test]
    fn the_first_version_gets_everything_but_images() {
        for message in every_message() {
            let first = message.to_first_version().unwrap();
            let back = Message::from(first);
            match message {
                Message::Hello(hello) => {
                    let Message::Hello(back) = back else {
                        panic!("another message");
                    };
                    assert_eq!(back.version, crate::PROTOCOL_VERSION);
                    assert_eq!(back.history, hello.history);
                    assert_eq!(back.capabilities, Capabilities::NONE);
                }
                Message::HistoryItems(_) => {
                    assert_eq!(back, Message::HistoryItems(vec![text(1, 5)]));
                }
                other => assert_eq!(back, other),
            }
        }
        assert_eq!(Message::ItemPush(image(1)).to_first_version(), None);
        let images = Message::HistoryItems(vec![image(1), image(2)]);
        assert_eq!(images.to_first_version(), None);
    }
}
