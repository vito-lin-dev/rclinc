//! Clipboard items and the policy deciding which text may become one.

use std::{fmt, str::FromStr, sync::Arc};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::{DeviceId, LamportTs, hex};

/// Largest clipboard text that is synchronised, in bytes.
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// Clipboard text.
///
/// Clones share one allocation, which is wiped when the last clone is
/// dropped. `Debug` shows only the length and the hash prefix, so the content
/// cannot reach a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipText(Arc<Zeroizing<String>>);

impl ClipText {
    /// Takes ownership of `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Arc::new(Zeroizing::new(text.into())))
    }

    /// The text itself. Do not log it.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Length in bytes.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the text is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for ClipText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hash = ContentHash::of(self.as_str());
        write!(f, "ClipText({} bytes, {})", self.len(), hash.short())
    }
}

impl Serialize for ClipText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ClipText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}

/// SHA-256 of what was copied.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Hashes the bytes of `text`.
    pub fn of(text: &str) -> Self {
        Self::of_bytes(text.as_bytes())
    }

    /// Hashes the bytes of a file.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// A hash that has come from another device.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The whole hash, to send it to another device.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The first eight hex digits, the most that may appear in logs.
    pub fn short(&self) -> String {
        format!("{self:?}")
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        hex::write(f, &self.0[..4])
    }
}

/// The first hex digits of a [`ContentHash`], as people type them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HashPrefix(String);

impl HashPrefix {
    /// Whether `hash` starts with these digits.
    pub fn matches(&self, hash: &ContentHash) -> bool {
        struct Full<'a>(&'a ContentHash);
        impl fmt::Display for Full<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                hex::write(f, &self.0.0)
            }
        }
        Full(hash).to_string().starts_with(&self.0)
    }
}

/// The text is not the beginning of a hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a hash consists of up to 64 hexadecimal digits")]
pub struct ParseHashPrefixError;

impl FromStr for HashPrefix {
    type Err = ParseHashPrefixError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.chars().all(|c| c.is_ascii_hexdigit());
        if digits && (1..=64).contains(&text.len()) {
            Ok(Self(text.to_ascii_lowercase()))
        } else {
            Err(ParseHashPrefixError)
        }
    }
}

/// One entry of the shared history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Position in the shared order and unique id.
    pub ts: LamportTs,
    /// The device the text was copied on; always equal to `ts.device`.
    pub origin: DeviceId,
    /// Hash of `text`.
    pub hash: ContentHash,
    /// The copied text.
    pub text: ClipText,
}

/// Why an item received from another device was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ItemError {
    /// The text exceeds [`MAX_TEXT_BYTES`], or the image one of its limits.
    #[error("it exceeds the size limit")]
    TooLarge,
    /// The image has no pixels or no bytes.
    #[error("the image is empty")]
    EmptyImage,
    /// This device has not asked for images.
    #[error("images are not wanted here")]
    UnwantedImage,
    /// The hash belongs to a different text.
    #[error("hash does not match the text")]
    HashMismatch,
    /// `origin` and `ts.device` differ.
    #[error("origin does not match the timestamp")]
    OriginMismatch,
    /// The origin never was a member or has been revoked.
    #[error("the device it was copied on is not a member")]
    OriginNotMember,
}

impl Item {
    /// Creates an item for text copied by `ts.device`.
    pub fn new(ts: LamportTs, text: ClipText) -> Self {
        Self {
            ts,
            origin: ts.device,
            hash: ContentHash::of(text.as_str()),
            text,
        }
    }

    /// Checks everything that can be judged from the item alone.
    pub fn validate(&self) -> Result<(), ItemError> {
        if self.text.len() > MAX_TEXT_BYTES {
            Err(ItemError::TooLarge)
        } else if self.origin != self.ts.device {
            Err(ItemError::OriginMismatch)
        } else if self.hash != ContentHash::of(self.text.as_str()) {
            Err(ItemError::HashMismatch)
        } else {
            Ok(())
        }
    }
}

/// What a clipboard backend knows about the sensitivity of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sensitivity {
    /// Marked by its source as a secret or as transient.
    Sensitive,
    /// The platform can mark secrets and this text is not marked.
    NotSensitive,
    /// The backend cannot see such marks.
    Unknown,
}

/// Why a locally copied text does not enter the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Marked as sensitive.
    Sensitive,
    /// Nothing to synchronise.
    Empty,
    /// Exceeds [`MAX_TEXT_BYTES`].
    TooLarge,
}

/// Applies the sensitivity and size policy to a locally copied text.
pub fn check_local_text(text: &ClipText, sensitivity: Sensitivity) -> Result<(), Refusal> {
    if sensitivity == Sensitivity::Sensitive {
        Err(Refusal::Sensitive)
    } else if text.is_empty() {
        Err(Refusal::Empty)
    } else if text.len() > MAX_TEXT_BYTES {
        Err(Refusal::TooLarge)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICE: DeviceId = DeviceId::from_bytes([1; 32]);

    fn item(text: &str) -> Item {
        let ts = LamportTs {
            counter: 1,
            device: DEVICE,
        };
        Item::new(ts, ClipText::new(text))
    }

    #[test]
    fn local_policy_covers_the_size_boundaries() {
        let check =
            |len| check_local_text(&ClipText::new("a".repeat(len)), Sensitivity::NotSensitive);
        assert_eq!(check(0), Err(Refusal::Empty));
        assert_eq!(check(1), Ok(()));
        assert_eq!(check(MAX_TEXT_BYTES), Ok(()));
        assert_eq!(check(MAX_TEXT_BYTES + 1), Err(Refusal::TooLarge));
    }

    #[test]
    fn size_is_counted_in_bytes_not_characters() {
        let text = "剪".repeat(MAX_TEXT_BYTES / 3 + 1);
        assert!(text.chars().count() < MAX_TEXT_BYTES);
        assert_eq!(
            check_local_text(&ClipText::new(text), Sensitivity::NotSensitive),
            Err(Refusal::TooLarge)
        );
    }

    #[test]
    fn sensitive_text_is_refused_and_unknown_is_accepted() {
        let text = ClipText::new("x");
        assert_eq!(
            check_local_text(&text, Sensitivity::Sensitive),
            Err(Refusal::Sensitive)
        );
        assert_eq!(check_local_text(&text, Sensitivity::Unknown), Ok(()));
    }

    #[test]
    fn validation_finds_every_inconsistency() {
        assert_eq!(item("ok").validate(), Ok(()));
        assert_eq!(item(&"a".repeat(MAX_TEXT_BYTES)).validate(), Ok(()));
        assert_eq!(
            item(&"a".repeat(MAX_TEXT_BYTES + 1)).validate(),
            Err(ItemError::TooLarge)
        );

        let mut wrong_hash = item("ok");
        wrong_hash.hash = ContentHash::of("other");
        assert_eq!(wrong_hash.validate(), Err(ItemError::HashMismatch));

        let mut wrong_origin = item("ok");
        wrong_origin.origin = DeviceId::from_bytes([2; 32]);
        assert_eq!(wrong_origin.validate(), Err(ItemError::OriginMismatch));

        let mut far_ahead = item("ok");
        far_ahead.ts.counter = u64::MAX;
        assert_eq!(far_ahead.validate(), Ok(()));
    }

    #[test]
    fn debug_output_hides_the_text() {
        let debug = format!("{:?}", item("RCLINC_TEST_MARKER_debug"));
        assert!(!debug.contains("RCLINC_TEST_MARKER_"), "{debug}");
        assert!(debug.contains("24 bytes"), "{debug}");
    }
}
