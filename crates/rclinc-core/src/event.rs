//! Things the user should be able to find out about later.

use std::{fmt, net::SocketAddr};

use serde::{Deserialize, Serialize};

use crate::{DeviceId, DeviceName, FetchError, ItemError, MembershipError, PairingError};

/// Why this device and a member cannot understand each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionGap {
    /// It speaks none of the protocols of this version. It cannot be told which one is newer.
    Other,
    /// It says that it speaks a newer version.
    Newer,
}

/// How much attention an event deserves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Expected during normal use.
    Info,
    /// Worth checking.
    Warning,
}

/// An entry of the event log. Never contains clipboard text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A device joined the group.
    DeviceJoined {
        /// The new device.
        device: DeviceId,
        /// Its name.
        name: DeviceName,
        /// The member that vouched for it.
        introducer: DeviceId,
        /// Whether that member has been revoked.
        introducer_revoked: bool,
    },
    /// A device was revoked.
    DeviceRevoked {
        /// The revoked device.
        device: DeviceId,
        /// The member that revoked it.
        issuer: DeviceId,
    },
    /// This device was revoked and stopped synchronising.
    LocalDeviceRevoked,
    /// A connection from a device outside the group was refused.
    NonMemberRejected {
        /// The device that tried to connect.
        device: DeviceId,
    },
    /// Joining a group failed.
    JoinFailed {
        /// The member that was contacted.
        peer: DeviceId,
        /// Why.
        error: MembershipError,
    },
    /// Pairing with a one-time code failed. The code is void.
    PairingFailed {
        /// The device at the other end.
        device: DeviceId,
        /// Why.
        error: PairingError,
    },
    /// A batch of membership records was refused.
    MembershipRefused {
        /// The sender.
        peer: DeviceId,
        /// Why.
        error: MembershipError,
    },
    /// Membership records with bad signatures were dropped.
    RecordsDropped {
        /// The sender.
        peer: DeviceId,
        /// How many.
        count: usize,
    },
    /// A history item was dropped.
    ItemDropped {
        /// The sender.
        peer: DeviceId,
        /// Why.
        error: ItemError,
    },
    /// A peer sent something the protocol does not allow.
    ProtocolViolation {
        /// The sender.
        peer: DeviceId,
        /// What was wrong.
        problem: String,
    },
    /// A member uses a version of rclinc that does not go together with this one.
    OtherVersion {
        /// The member.
        peer: DeviceId,
        /// What is known about its version.
        gap: VersionGap,
        /// The address set for it, if nothing has proven that the member is there: another
        /// program would give the same answer.
        address: Option<SocketAddr>,
    },
    /// Another device answered at the address that was set for a member.
    WrongDevice {
        /// The member.
        device: DeviceId,
        /// The address set for it.
        address: SocketAddr,
    },
    /// An image copied here exceeds the limits and stays here.
    ImageTooLarge,
    /// A device sent an image that is not what its item describes, or none that is allowed.
    ImageRefused {
        /// The device.
        peer: DeviceId,
        /// What was wrong.
        error: FetchError,
    },
    /// None of the connected devices could send an image.
    ImageUnavailable,
    /// The logical clock cannot advance any more.
    ClockExhausted,
}

impl Event {
    /// How much attention the event deserves.
    pub fn severity(&self) -> Severity {
        match self {
            Self::DeviceJoined {
                introducer_revoked: false,
                ..
            }
            | Self::DeviceRevoked { .. } => Severity::Info,
            _ => Severity::Warning,
        }
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceJoined {
                device,
                name,
                introducer,
                introducer_revoked,
            } => {
                write!(
                    f,
                    "device {device} ({name}) joined, introduced by {introducer}"
                )?;
                if *introducer_revoked {
                    write!(f, ", which has been revoked")?;
                }
                Ok(())
            }
            Self::DeviceRevoked { device, issuer } => {
                write!(f, "device {device} was revoked by {issuer}")
            }
            Self::LocalDeviceRevoked => f.write_str("this device was revoked, sync stopped"),
            Self::NonMemberRejected { device } => {
                write!(f, "refused a connection from non-member {device}")
            }
            Self::JoinFailed { peer, error } => write!(f, "joining via {peer} failed: {error}"),
            Self::PairingFailed { device, error } => {
                write!(f, "pairing with {device} failed: {error}")
            }
            Self::MembershipRefused { peer, error } => {
                write!(f, "refused membership records from {peer}: {error}")
            }
            Self::RecordsDropped { peer, count } => {
                write!(
                    f,
                    "dropped {count} badly signed membership records from {peer}"
                )
            }
            Self::ItemDropped { peer, error } => {
                write!(f, "dropped a history item from {peer}: {error}")
            }
            Self::ProtocolViolation { peer, problem } => {
                write!(f, "closed the connection to {peer}: {problem}")
            }
            Self::OtherVersion { peer, gap, address } => {
                let version = match gap {
                    VersionGap::Other => "another version",
                    VersionGap::Newer => "a newer version",
                };
                write!(
                    f,
                    "device {peer} uses {version} of rclinc; install the newest one on all devices"
                )?;
                if let Some(address) = address {
                    write!(
                        f,
                        ". If it has it already, check {address}, the address set for it: another \
                         program may be there"
                    )?;
                }
                Ok(())
            }
            Self::WrongDevice { device, address } => {
                write!(
                    f,
                    "another device answered instead of {device}; check {address}, the address \
                     set for it with `rclinc peers set-addr`"
                )
            }
            Self::ImageTooLarge => f.write_str("a copied image is too large and stays here"),
            Self::ImageRefused { peer, error } => {
                write!(f, "refused an image from {peer}: {error}")
            }
            Self::ImageUnavailable => {
                f.write_str("no connected device could send an image; it can be tried again")
            }
            Self::ClockExhausted => f.write_str("the logical clock is exhausted"),
        }
    }
}
