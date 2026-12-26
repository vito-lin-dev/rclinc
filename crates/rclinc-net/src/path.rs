//! How the data of a connection travels.

use std::{net::SocketAddr, time::Duration};

use iroh::{TransportAddr, endpoint::Connection};

/// Kind of a network path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    /// Straight from device to device.
    Direct,
    /// Through a relay, which only sees encrypted data.
    Relay,
}

/// The path a connection uses right now. It may change at any time: most
/// connections start on a relay and become direct after a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerPath {
    /// Kind of the path.
    pub kind: PathKind,
    /// Where it leads: address and port of the other device, or the host name of the relay.
    pub remote: String,
    /// Estimated time to the other device and back.
    pub rtt: Duration,
}

impl PeerPath {
    /// Looks at the path selected for sending. `None` if there is none at the
    /// moment.
    pub(crate) fn of(connection: &Connection) -> Option<Self> {
        let paths = connection.paths();
        let selected = paths.iter().find(|path| path.is_selected())?;
        let (kind, remote) = match selected.remote_addr() {
            TransportAddr::Relay(url) => (PathKind::Relay, url.host_str()?.to_owned()),
            TransportAddr::Ip(address) => {
                let address = SocketAddr::new(address.ip().to_canonical(), address.port());
                (PathKind::Direct, address.to_string())
            }
            _ => return None,
        };
        let rtt = selected.rtt();
        Some(Self { kind, remote, rtt })
    }
}
