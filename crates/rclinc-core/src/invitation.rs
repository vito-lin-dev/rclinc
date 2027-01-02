//! What a QR code says, so that a phone can join without typing anything.
//!
//! It only stands for what the user could also type: the id of a member, the pairing code and
//! addresses. Nothing in it is trusted (S36): whoever has read one asks the user before doing
//! anything with it.

use std::{
    fmt,
    net::{IpAddr, SocketAddr},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{DeviceId, PairingCode, parse_address};

/// Every QR code of rclinc starts with this. It is no link, so no other app offers to open it
/// with this one (D89).
const MARK: &str = "RCLINC";

/// The only format there is so far.
const FORMAT: &str = "1";

/// More addresses make the picture harder to read.
const MAX_ADDRESSES: usize = 3;

/// Enough for three long addresses. Anything longer does not come from rclinc.
const MAX_LENGTH: usize = 300;

/// An offer to join through a member. Written in the characters that take the least space in a QR
/// code: `RCLINC 1 <DeviceId> <code>[ <IP>+<port>]...`, with at most three addresses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invitation {
    device: DeviceId,
    code: PairingCode,
    addresses: Vec<SocketAddr>,
}

impl Invitation {
    /// Offers to join through `device`, which shows `code`. Of its addresses, those remain that
    /// most likely work for somebody close to it.
    pub fn new(device: DeviceId, code: PairingCode, addresses: &[SocketAddr]) -> Self {
        let addresses = addresses.iter();
        let addresses = addresses.map(|it| SocketAddr::new(it.ip().to_canonical(), it.port()));
        let mut addresses: Vec<_> = addresses.filter(|it| is_usable(*it)).collect();
        if addresses.iter().any(|it| !it.ip().is_loopback()) {
            addresses.retain(|it| !it.ip().is_loopback());
        }
        addresses.sort_by_key(|it| (rank(it.ip()), *it));
        addresses.dedup();
        addresses.truncate(MAX_ADDRESSES);
        Self {
            device,
            code,
            addresses,
        }
    }

    /// The member. Its key proves that the right one answers.
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// What it shows below the QR code.
    pub fn code(&self) -> &PairingCode {
        &self.code
    }

    /// Where it may be, only for this one attempt.
    pub fn addresses(&self) -> &[SocketAddr] {
        &self.addresses
    }
}

fn is_usable(address: SocketAddr) -> bool {
    let is_for_many = match address.ip() {
        IpAddr::V4(ip) => ip.is_multicast() || ip.is_broadcast(),
        IpAddr::V6(ip) => ip.is_multicast(),
    };
    !is_for_many && parse_address(&address.to_string()) == Ok(address)
}

/// Less is better: first what the networks of homes and offices use, and last what usually
/// belongs to virtual machines or to nobody else.
fn rank(ip: IpAddr) -> u8 {
    match ip {
        IpAddr::V4(ip) => match ip.octets() {
            [192, 168, ..] => 0,
            [10, ..] => 1,
            [172, 16..=31, ..] => 3,
            [169, 254, ..] => 6,
            _ => 2,
        },
        IpAddr::V6(ip) if ip.is_unique_local() => 5,
        IpAddr::V6(_) => 4,
    }
}

impl fmt::Display for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let device = self.device.to_string().to_uppercase();
        write!(f, "{MARK} {FORMAT} {device} {}", self.code)?;
        for address in &self.addresses {
            let ip = address.ip().to_string().to_uppercase();
            write!(f, " {ip}+{}", address.port())?;
        }
        Ok(())
    }
}

/// Why a text is no invitation that can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParseInvitationError {
    /// It is about something else.
    #[error("this does not come from rclinc")]
    Foreign,
    /// A later version of rclinc has written it.
    #[error("this comes from a newer version of rclinc")]
    Newer,
    /// Something is missing or wrong.
    #[error("this is damaged")]
    Damaged,
}

impl FromStr for Invitation {
    type Err = ParseInvitationError;

    /// Takes only what [`Invitation`] itself would write, letter by letter.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        use ParseInvitationError::{Damaged, Foreign, Newer};
        let rest = text.strip_prefix(MARK).ok_or(Foreign)?;
        let rest = rest.strip_prefix(' ').ok_or(Foreign)?;
        let (format, rest) = rest.split_once(' ').ok_or(Damaged)?;
        if format != FORMAT {
            let is_number = !format.is_empty() && format.bytes().all(|it| it.is_ascii_digit());
            return Err(if is_number { Newer } else { Damaged });
        }
        if text.len() > MAX_LENGTH {
            return Err(Damaged);
        }
        let mut parts = rest.split(' ');
        let device = parts.next().ok_or(Damaged)?;
        let device = device.to_lowercase().parse().map_err(|_| Damaged)?;
        let code = parts.next().ok_or(Damaged)?;
        let code = code.parse().map_err(|_| Damaged)?;
        let addresses = parts.map(|part| {
            let (ip, port) = part.split_once('+')?;
            Some(SocketAddr::new(ip.parse().ok()?, port.parse().ok()?))
        });
        let addresses = addresses.collect::<Option<Vec<_>>>().ok_or(Damaged)?;
        let invitation = Self::new(device, code, &addresses);
        // Also refuses too many addresses and those that make no sense.
        if invitation.to_string() == text {
            Ok(invitation)
        } else {
            Err(Damaged)
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const DEVICE: DeviceId = DeviceId::from_bytes([0xab; 32]);

    fn invitation(addresses: &[&str]) -> Invitation {
        let addresses: Vec<_> = addresses.iter().map(|it| it.parse().unwrap()).collect();
        let code = PairingCode::try_from(12_345).unwrap();
        Invitation::new(DEVICE, code, &addresses)
    }

    #[test]
    fn it_is_short_and_says_everything() {
        let id = "AB".repeat(32);
        let text = invitation(&["192.0.2.7:7420", "[2001:db8::7]:7421"]).to_string();
        assert_eq!(
            text,
            format!("RCLINC 1 {id} 012345 192.0.2.7+7420 2001:DB8::7+7421")
        );
        let allowed = |c: char| c.is_ascii_digit() || c.is_ascii_uppercase() || " +.:".contains(c);
        assert!(text.chars().all(allowed), "{text}");
    }

    #[test]
    fn the_addresses_that_help_most_remain() {
        let all = [
            "127.0.0.1:1",
            "[fe80::1]:1",
            "0.0.0.0:1",
            "224.0.0.251:1",
            "[2001:db8::7]:1",
            "172.17.0.1:1",
            "203.0.113.9:1",
            "10.0.0.4:1",
            "192.168.1.5:1",
            "[::ffff:192.168.1.5]:1",
        ];
        let addresses = invitation(&all).addresses().to_vec();
        let expected = ["192.168.1.5:1", "10.0.0.4:1", "203.0.113.9:1"];
        assert_eq!(addresses, expected.map(|it| it.parse().unwrap()));
        // For tests on a single computer.
        let only = invitation(&["127.0.0.1:1", "0.0.0.0:2"]);
        assert_eq!(only.addresses(), ["127.0.0.1:1".parse().unwrap()]);
    }

    #[test]
    fn invariant_s36_anything_else_is_refused_and_told_apart() {
        use ParseInvitationError::*;
        let id = "AB".repeat(32);
        let lower = "ab".repeat(32);
        for (text, expected) in [
            (String::new(), Foreign),
            ("https://example.com/".to_owned(), Foreign),
            (format!("rclinc 1 {id} 012345"), Foreign),
            (format!("RCLINC2 1 {id} 012345"), Foreign),
            (format!("RCLINC 2 {id} 012345"), Newer),
            ("RCLINC 17 something else".to_owned(), Newer),
            (format!("RCLINC x {id} 012345"), Damaged),
            ("RCLINC 1".to_owned(), Damaged),
            (format!("RCLINC 1 {id}"), Damaged),
            (format!("RCLINC 1 {lower} 012345"), Damaged),
            (format!("RCLINC 1 {id} 12345"), Damaged),
            (format!("RCLINC 1 {id} 0123456"), Damaged),
            (format!("RCLINC 1 {id} 012345 "), Damaged),
            (format!("RCLINC 1 {id} 012345 192.0.2.7"), Damaged),
            (format!("RCLINC 1 {id} 012345 192.0.2.7+0"), Damaged),
            (format!("RCLINC 1 {id} 012345 192.0.2.7+70000"), Damaged),
            (format!("RCLINC 1 {id} 012345 FE80::1+1"), Damaged),
            (format!("RCLINC 1 {id} 012345 224.0.0.1+1"), Damaged),
            (format!("RCLINC 1 {id} 012345 example.com+1"), Damaged),
            (
                format!("RCLINC 1 {id} 012345{}", " 192.0.2.7+1".repeat(40)),
                Damaged,
            ),
            (
                format!("RCLINC 1 {id} 012345 10.0.0.1+1 10.0.0.2+1 10.0.0.3+1 10.0.0.4+1"),
                Damaged,
            ),
        ] {
            assert_eq!(text.parse::<Invitation>(), Err(expected), "{text}");
        }
    }

    proptest! {
        #[test]
        fn what_is_written_can_be_read(
            device: [u8; 32],
            code in 0u32..1_000_000,
            addresses: Vec<SocketAddr>,
        ) {
            let code = PairingCode::try_from(code).unwrap();
            let invitation = Invitation::new(DeviceId::from_bytes(device), code, &addresses);
            prop_assert!(invitation.addresses().len() <= MAX_ADDRESSES);
            let text = invitation.to_string();
            prop_assert!(text.len() <= MAX_LENGTH);
            prop_assert_eq!(text.parse(), Ok(invitation));
        }

        #[test]
        fn invariant_s36_no_text_causes_trouble(
            text in any::<String>().prop_union("RCLINC [0-9]{0,2} [0-9A-F]{60,66} [0-9]{5,7}( [0-9A-F:.]{0,20}\\+[0-9]{0,6}){0,4}"),
        ) {
            if let Ok(invitation) = text.parse::<Invitation>() {
                prop_assert_eq!(invitation.to_string(), text);
            }
        }

        #[test]
        fn a_damaged_one_is_never_taken_for_the_same(at in 0usize..90, with in "[0-9A-Z +.:]") {
            let original = invitation(&["192.0.2.7:7420"]);
            let mut text = original.to_string();
            let at = at.min(text.len() - 1);
            let is_different = text[at..=at] != with;
            text.replace_range(at..=at, &with);
            prop_assert_eq!(text.parse::<Invitation>() != Ok(original), is_different);
        }
    }
}
