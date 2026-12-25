//! Where to find a device.

use std::{fmt, net::SocketAddr, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{DeviceId, ParseDeviceIdError};

/// A device and possibly the address where it should be, written
/// `<DeviceId>[@<IP>:<port>]`.
///
/// The address is only a hint for finding the device. Whether the right one answers
/// is proven by its key alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerAddr {
    /// The device.
    pub device: DeviceId,
    /// Where it should be.
    pub address: Option<SocketAddr>,
}

impl From<DeviceId> for PeerAddr {
    fn from(device: DeviceId) -> Self {
        Self {
            device,
            address: None,
        }
    }
}

impl fmt::Display for PeerAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.address {
            None => self.device.fmt(f),
            Some(address) => write!(f, "{}@{address}", self.device),
        }
    }
}

/// Why a text does not name a device and its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParsePeerAddrError {
    /// The part before the `@`.
    #[error(transparent)]
    Device(#[from] ParseDeviceIdError),
    /// The part after it.
    #[error(transparent)]
    Address(#[from] ParseAddressError),
}

/// The text is not an address a device can be reached at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "an address is written <IP>:<port>, or [<IP>]:<port> for IPv6; \
     names and link-local addresses (fe80::) are not possible"
)]
pub struct ParseAddressError;

/// Reads an address. There are no names, because looking them up would tell a DNS
/// server about them. Link-local IPv6 addresses mean nothing without a network
/// interface, the number of which can change with every start.
pub fn parse_address(text: &str) -> Result<SocketAddr, ParseAddressError> {
    let address: SocketAddr = text.parse().map_err(|_| ParseAddressError)?;
    let needs_interface = matches!(address, SocketAddr::V6(address)
        if address.scope_id() != 0 || address.ip().is_unicast_link_local());
    if address.ip().is_unspecified() || address.port() == 0 || needs_interface {
        return Err(ParseAddressError);
    }
    Ok(address)
}

impl FromStr for PeerAddr {
    type Err = ParsePeerAddrError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (device, address) = match text.split_once('@') {
            None => (text, None),
            Some((device, address)) => (device, Some(parse_address(address)?)),
        };
        Ok(Self {
            device: device.parse()?,
            address,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICE: DeviceId = DeviceId::from_bytes([0xab; 32]);

    fn parse(rest: &str) -> Result<PeerAddr, ParsePeerAddrError> {
        format!("{DEVICE}{rest}").parse()
    }

    #[test]
    fn a_device_can_come_with_an_address() {
        assert_eq!(parse(""), Ok(DEVICE.into()));
        for text in ["192.0.2.7:7420", "[2001:db8::7]:7420", "127.0.0.1:1"] {
            let peer = parse(&format!("@{text}")).unwrap();
            assert_eq!(peer.device, DEVICE);
            assert_eq!(peer.address, Some(text.parse().unwrap()));
            assert_eq!(peer.to_string(), format!("{DEVICE}@{text}"));
        }
    }

    #[test]
    fn anything_but_ip_and_port_is_refused() {
        for rest in [
            "@",
            "@192.0.2.7",
            "@192.0.2.7:",
            "@:7420",
            "@192.0.2.7:0",
            "@192.0.2.7:65536",
            "@0.0.0.0:7420",
            "@[::]:7420",
            "@2001:db8::7:7420",
            "@[2001:db8::7]",
            "@localhost:7420",
            "@laptop.example:7420",
            "@192.0.2.7:7420@192.0.2.8:7420",
            "@@192.0.2.7:7420",
            "@192.0.2.7:7420 ",
            // Only valid together with a network interface, which is not stored.
            "@[fe80::1]:7420",
            "@[fe80::1%3]:7420",
            "@[2001:db8::7%3]:7420",
        ] {
            let expected = Err(ParsePeerAddrError::Address(ParseAddressError));
            assert_eq!(parse(rest), expected, "{rest}");
        }
        let no_device = "@192.0.2.7:7420".parse::<PeerAddr>();
        assert_eq!(no_device, Err(ParseDeviceIdError.into()));
    }
}
