//! Things the user should be able to find out about later.

use std::{fmt, net::SocketAddr};

use crate::{DeviceId, DeviceName, ItemError, MembershipError, PairingError};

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
    /// Another device answered at the address that was set for a member.
    WrongDevice {
        /// The member.
        device: DeviceId,
        /// The address set for it.
        address: SocketAddr,
    },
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
            Self::WrongDevice { device, address } => {
                write!(
                    f,
                    "another device answered instead of {device}; check {address}, the address \
                     set for it with `rclinc peers set-addr`"
                )
            }
            Self::ClockExhausted => f.write_str("the logical clock is exhausted"),
        }
    }
}
