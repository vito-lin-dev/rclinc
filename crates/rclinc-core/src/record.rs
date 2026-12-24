//! Signed membership statements.

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{DeviceId, DeviceKey, DeviceName, LamportTs, clock::MAX_COUNTER};

/// Prefix of every signed statement, so that a signature made here can never
/// be mistaken for one made for another purpose.
const DOMAIN: &[u8] = b"rclinc/membership/1";

/// What a membership record says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Statement {
    /// `introducer` vouches for `device`. The first record of a group is the
    /// genesis record, where a device introduces itself.
    Join {
        /// The device being added.
        device: DeviceId,
        /// Its name.
        name: DeviceName,
        /// The member that added it.
        introducer: DeviceId,
        /// When, in logical time of the introducer.
        ts: LamportTs,
    },
    /// `issuer` permanently removes `device`.
    Revoke {
        /// The device being removed.
        device: DeviceId,
        /// The member that removed it.
        issuer: DeviceId,
        /// When, in logical time of the issuer.
        ts: LamportTs,
    },
}

impl Statement {
    /// The device that has to sign this statement.
    pub fn signer(&self) -> DeviceId {
        match self {
            Self::Join { introducer, .. } => *introducer,
            Self::Revoke { issuer, .. } => *issuer,
        }
    }

    fn ts(&self) -> LamportTs {
        match self {
            Self::Join { ts, .. } | Self::Revoke { ts, .. } => *ts,
        }
    }

    /// The canonical bytes covered by the signature. All fields but the last
    /// have a fixed size, so two statements never share an encoding.
    fn signed_bytes(&self) -> Vec<u8> {
        let (kind, device, name) = match self {
            Self::Join { device, name, .. } => (0, device, name.as_str()),
            Self::Revoke { device, .. } => (1, device, ""),
        };
        let mut bytes = DOMAIN.to_vec();
        bytes.push(kind);
        bytes.extend(device.as_bytes());
        bytes.extend(self.signer().as_bytes());
        bytes.extend(self.ts().counter.to_be_bytes());
        bytes.extend(self.ts().device.as_bytes());
        bytes.extend(name.as_bytes());
        bytes
    }
}

/// An ed25519 signature, split in halves because serde supports arrays only
/// up to 32 elements.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Signature([u8; 32], [u8; 32]);

impl Signature {
    fn from_bytes(bytes: [u8; 64]) -> Self {
        let mut halves = Self([0; 32], [0; 32]);
        halves.0.copy_from_slice(&bytes[..32]);
        halves.1.copy_from_slice(&bytes[32..]);
        halves
    }

    fn to_bytes(self) -> [u8; 64] {
        let mut bytes = [0; 64];
        bytes[..32].copy_from_slice(&self.0);
        bytes[32..].copy_from_slice(&self.1);
        bytes
    }
}

impl fmt::Debug for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Signature")
    }
}

/// A statement together with the signature of its signer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Record {
    statement: Statement,
    signature: Signature,
}

impl Record {
    /// Creates the genesis record of a new group.
    pub fn genesis(key: &DeviceKey, name: DeviceName, ts: LamportTs) -> Self {
        Self::join(key, key.id(), name, ts)
    }

    /// Vouches for `device` with the introducer's key.
    pub fn join(key: &DeviceKey, device: DeviceId, name: DeviceName, ts: LamportTs) -> Self {
        Self::sign(
            key,
            Statement::Join {
                device,
                name,
                introducer: key.id(),
                ts,
            },
        )
    }

    /// Revokes `device` with the issuer's key.
    pub fn revoke(key: &DeviceKey, device: DeviceId, ts: LamportTs) -> Self {
        Self::sign(
            key,
            Statement::Revoke {
                device,
                issuer: key.id(),
                ts,
            },
        )
    }

    fn sign(key: &DeviceKey, statement: Statement) -> Self {
        let signature = Signature::from_bytes(key.sign(&statement.signed_bytes()));
        Self {
            statement,
            signature,
        }
    }

    /// What the record says. Only meaningful if [`Record::verify`] holds.
    pub fn statement(&self) -> &Statement {
        &self.statement
    }

    /// Whether the record was signed by the device it claims, and its
    /// timestamp belongs to that device.
    pub fn verify(&self) -> bool {
        let ts = self.statement.ts();
        let signer = self.statement.signer();
        ts.device == signer
            && ts.counter <= MAX_COUNTER
            && signer.verifies(&self.statement.signed_bytes(), &self.signature.to_bytes())
    }

    /// Hash over statement and signature, the unit of the membership digest.
    pub(crate) fn canonical_hash(&self) -> [u8; 32] {
        Sha256::new()
            .chain_update(self.signature.to_bytes())
            .chain_update(self.statement.signed_bytes())
            .finalize()
            .into()
    }

    /// Whether this record founds a group.
    pub fn is_genesis(&self) -> bool {
        matches!(&self.statement, Statement::Join { device, introducer, .. } if device == introducer)
    }
}
