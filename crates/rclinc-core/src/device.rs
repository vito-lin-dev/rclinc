//! Device identity: public ids, names and the signing key.

use std::{fmt, str::FromStr};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::hex;

/// Longest accepted device name, in bytes.
pub const MAX_NAME_BYTES: usize = 64;

/// The ed25519 public key of a device. It is the same value as the iroh
/// `EndpointId`, so the transport proves it for every connection.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId([u8; 32]);

impl DeviceId {
    /// Wraps raw public key bytes. The bytes are not checked to be a curve
    /// point; signatures by an invalid key simply never verify.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The raw public key bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The first ten hex digits, for logs and tables.
    pub fn short(&self) -> String {
        self.to_string().chars().take(10).collect()
    }

    /// Checks `signature` over `message` against this key.
    pub fn verifies(&self, message: &[u8], signature: &[u8; 64]) -> bool {
        VerifyingKey::from_bytes(&self.0).is_ok_and(|key| {
            key.verify_strict(message, &Signature::from_bytes(signature))
                .is_ok()
        })
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        hex::write(f, &self.0)
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceId({})", self.short())
    }
}

/// The text is not a 64 digit hex device id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a device id is 64 hexadecimal digits")]
pub struct ParseDeviceIdError;

impl FromStr for DeviceId {
    type Err = ParseDeviceIdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        hex::parse_32(text.trim())
            .map(Self)
            .ok_or(ParseDeviceIdError)
    }
}

/// A human readable device name.
///
/// Names arrive from other devices and end up on terminals, so control
/// characters are refused in addition to the length limit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceName(String);

/// Why a device name was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NameError {
    /// Nothing but whitespace.
    #[error("a device name must not be empty")]
    Empty,
    /// More than [`MAX_NAME_BYTES`].
    #[error("a device name must not exceed {MAX_NAME_BYTES} bytes")]
    TooLong,
    /// Contains a control character.
    #[error("a device name must not contain control characters")]
    ControlCharacter,
}

impl DeviceName {
    /// Validates `name`.
    pub fn new(name: impl Into<String>) -> Result<Self, NameError> {
        let name = name.into();
        if name.trim().is_empty() {
            Err(NameError::Empty)
        } else if name.len() > MAX_NAME_BYTES {
            Err(NameError::TooLong)
        } else if name.chars().any(char::is_control) {
            Err(NameError::ControlCharacter)
        } else {
            Ok(Self(name))
        }
    }

    /// The fallback name of a device whose user did not choose one.
    pub fn default_for(device: &DeviceId) -> Self {
        Self(format!("device-{}", device.short()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DeviceName {
    type Error = NameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<DeviceName> for String {
    fn from(name: DeviceName) -> Self {
        name.0
    }
}

impl fmt::Display for DeviceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The private key of this device.
///
/// It is wiped on drop and never printed: `Debug` shows only the public id.
#[derive(Clone)]
pub struct DeviceKey(SigningKey);

impl DeviceKey {
    /// Restores a key from its 32 secret bytes.
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        Self(SigningKey::from_bytes(bytes))
    }

    /// The secret bytes, wiped when the returned value is dropped.
    pub fn to_bytes(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.0.to_bytes())
    }

    /// The public id belonging to this key.
    pub fn id(&self) -> DeviceId {
        DeviceId(self.0.verifying_key().to_bytes())
    }

    /// Signs a message. Callers prepend their own domain separator.
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.0.sign(message).to_bytes()
    }
}

impl fmt::Debug for DeviceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceKey(<redacted>, {:?})", self.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_id_round_trips_through_text() {
        let id = DeviceKey::from_bytes(&[7; 32]).id();
        assert_eq!(id.to_string().parse(), Ok(id));
        assert_eq!(format!("  {id}\n").parse(), Ok(id));
    }

    #[test]
    fn malformed_device_ids_are_refused() {
        for text in [
            "",
            "abcd",
            &"g".repeat(64),
            &"a".repeat(65),
            &"é".repeat(32),
        ] {
            assert_eq!(text.parse::<DeviceId>(), Err(ParseDeviceIdError), "{text}");
        }
    }

    #[test]
    fn names_are_limited_in_length_and_content() {
        assert!(DeviceName::new("a".repeat(MAX_NAME_BYTES)).is_ok());
        assert_eq!(
            DeviceName::new("a".repeat(MAX_NAME_BYTES + 1)),
            Err(NameError::TooLong)
        );
        assert_eq!(DeviceName::new(" "), Err(NameError::Empty));
        assert_eq!(
            DeviceName::new("a\u{1b}[2J"),
            Err(NameError::ControlCharacter)
        );
        assert!(DeviceName::new("書房的電腦").is_ok());
    }

    #[test]
    fn signatures_verify_only_for_the_signed_message() {
        let key = DeviceKey::from_bytes(&[7; 32]);
        let signature = key.sign(b"hello");
        assert!(key.id().verifies(b"hello", &signature));
        assert!(!key.id().verifies(b"hallo", &signature));
        assert!(!DeviceId::from_bytes([0xff; 32]).verifies(b"hello", &signature));
    }

    #[test]
    fn invariant_s8_private_key_is_not_in_debug_output() {
        let key = DeviceKey::from_bytes(&[0xab; 32]);
        let debug = format!("{key:?} {key:#?}");
        assert!(!debug.contains("abab"));
        assert!(!debug.contains("171"));
        assert!(debug.contains("redacted"));
    }
}
