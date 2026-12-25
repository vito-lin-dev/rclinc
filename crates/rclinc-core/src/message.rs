//! Messages of the sync protocol.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{
    DeviceName, HISTORY_LEN, Item, LamportTs, Record,
    codec::{FrameError, MAX_FRAME_BYTES, decode_payload, encode_frame},
    membership::MAX_RECORDS,
};

/// ALPN of the sync protocol. The version is part of the string, so versions
/// can coexist on one endpoint.
pub const SYNC_ALPN: &[u8] = b"rclinc/sync/1";

/// Version announced in [`Hello`].
pub const PROTOCOL_VERSION: u16 = 1;

/// Digest over a set of membership records.
pub type MembershipDigest = [u8; 32];

/// First message in each direction. Sent again after a revocation, which may
/// leave a device with fewer items than others.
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
}

/// Why a connection is being closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ByeReason {
    /// The sender is shutting down.
    Shutdown,
    /// The receiver is not, or no longer, a member.
    NotMember,
    /// The sender itself is no longer a member.
    SenderRevoked,
    /// Another connection between the same devices is kept instead.
    Duplicate,
    /// The receiver violated the protocol.
    ProtocolError,
}

/// Everything that travels over a sync connection.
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

    /// Decodes a frame payload and enforces the entry limits. Item contents
    /// are judged by the engine, which drops bad items one by one.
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
    /// Ten items of the maximum size do not fit into a single one.
    pub fn history_batches(items: Vec<Item>) -> Vec<Self> {
        /// Generous upper bound for everything in an item but its text.
        const ITEM_OVERHEAD: usize = 256;
        let mut batches = Vec::new();
        let mut batch: Vec<Item> = Vec::new();
        let mut size = 0;
        for item in items {
            let item_size = item.text.len() + ITEM_OVERHEAD;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClipText, DeviceId, DeviceKey, MAX_TEXT_BYTES, codec::HEADER_BYTES};

    fn key() -> DeviceKey {
        DeviceKey::from_bytes(&[1; 32])
    }

    fn ts(counter: u64) -> LamportTs {
        LamportTs {
            counter,
            device: key().id(),
        }
    }

    fn item(counter: u64, len: usize) -> Item {
        Item::new(ts(counter), ClipText::new("a".repeat(len)))
    }

    fn name() -> DeviceName {
        DeviceName::new("測試機").unwrap()
    }

    fn hello(entries: u64) -> Message {
        Message::Hello(Hello {
            version: PROTOCOL_VERSION,
            name: name(),
            counter: 9,
            cleared_up_to: Some(ts(1)),
            history: (0..entries).map(ts).collect(),
            membership: [3; 32],
        })
    }

    fn round_trip(message: &Message) -> Result<Message, FrameError> {
        Message::from_payload(&message.to_frame()?[HEADER_BYTES..])
    }

    #[test]
    fn every_message_survives_a_round_trip() {
        let messages = [
            hello(10),
            Message::MembershipRecords(vec![
                Record::genesis(&key(), name(), ts(1)),
                Record::revoke(&key(), DeviceId::from_bytes([9; 32]), ts(2)),
            ]),
            Message::HistoryItems(vec![item(1, 5), item(2, 6)]),
            Message::ItemPush(item(3, MAX_TEXT_BYTES)),
            Message::ClearHistory { up_to: ts(4) },
            Message::Bye {
                reason: ByeReason::Shutdown,
            },
        ];
        for message in messages {
            assert_eq!(round_trip(&message), Ok(message));
        }
    }

    #[test]
    fn invariant_s6_lists_over_the_limit_are_refused() {
        assert_eq!(round_trip(&hello(11)), Err(FrameError::TooManyEntries));
        let items = Message::HistoryItems((0..11).map(|n| item(n, 1)).collect());
        assert_eq!(round_trip(&items), Err(FrameError::TooManyEntries));
    }

    #[test]
    fn a_full_history_of_maximum_items_is_split_into_sendable_frames() {
        let items: Vec<_> = (0..10).map(|n| item(n, MAX_TEXT_BYTES)).collect();
        let batches = Message::history_batches(items);
        assert_eq!(batches.len(), 10);
        assert!(batches.iter().all(|batch| batch.to_frame().is_ok()));

        let small = Message::history_batches((0..10).map(|n| item(n, 10)).collect());
        assert_eq!(small.len(), 1);
        assert!(Message::history_batches(Vec::new()).is_empty());
    }

    #[test]
    fn unknown_message_types_are_refused() {
        assert_eq!(Message::from_payload(&[6]), Err(FrameError::Malformed));
    }
}
