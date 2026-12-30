//! The membership gate: who may talk the sync protocol with this device.

use std::{
    collections::BTreeSet,
    sync::{Arc, PoisonError, RwLock},
};

use iroh::endpoint::{AfterHandshakeOutcome, Connection, EndpointHooks, Side};
use rclinc_core::{DeviceId, PAIR_ALPN, SYNC_ALPN, v2};
use tokio::sync::mpsc;

use crate::{
    network::{NetEvent, Peers},
    pairing::{self, Sponsor},
};

/// Close codes of a sync connection.
pub(crate) mod close_code {
    /// Regular end of the connection.
    pub(crate) const DONE: u32 = 0;
    /// The other side is not a member.
    pub(crate) const NOT_MEMBER: u32 = 1;
    /// Another connection between the same devices is kept.
    pub(crate) const DUPLICATE: u32 = 2;
    /// The other side violated the protocol.
    pub(crate) const PROTOCOL_ERROR: u32 = 3;
}

/// Shared list of the devices that may connect.
#[derive(Debug, Clone, Default)]
pub(crate) struct Gate(Arc<RwLock<Allowed>>);

#[derive(Debug, Default)]
struct Allowed {
    peers: BTreeSet<DeviceId>,
    accept_incoming: bool,
}

impl Gate {
    pub(crate) fn set(&self, peers: &Peers) {
        let mut allowed = self.0.write().unwrap_or_else(PoisonError::into_inner);
        allowed.peers = peers.devices.iter().map(|peer| peer.device).collect();
        allowed.accept_incoming = peers.accept_incoming;
    }

    /// Whether messages may be exchanged on a connection with `device`.
    pub(crate) fn allows(&self, device: &DeviceId, side: Side) -> bool {
        let allowed = self.0.read().unwrap_or_else(PoisonError::into_inner);
        allowed.peers.contains(device) && (side == Side::Client || allowed.accept_incoming)
    }

    /// Whether `device` is listed, no matter who may dial whom. The member that
    /// lets us in dials us as soon as it has added us, which is refused while we
    /// are still without a group but nothing to worry about.
    fn knows(&self, device: &DeviceId) -> bool {
        let allowed = self.0.read().unwrap_or_else(PoisonError::into_inner);
        allowed.peers.contains(device)
    }
}

/// First of the two membership checks. It runs as soon as the handshake has
/// proven the identity of the other side, before any handler sees the
/// connection. The protocol handler checks again.
///
/// Pairing connections do not need membership but an open pairing window.
#[derive(Debug)]
pub(crate) struct GateHook {
    pub(crate) sponsor: Sponsor,
    pub(crate) gate: Gate,
    pub(crate) events: mpsc::Sender<NetEvent>,
}

impl EndpointHooks for GateHook {
    async fn after_handshake(&self, connection: &Connection) -> AfterHandshakeOutcome {
        let device = DeviceId::from_bytes(*connection.remote_id().as_bytes());
        let side = connection.side();
        if connection.alpn() == PAIR_ALPN {
            if side == Side::Client || self.sponsor.is_available() {
                return AfterHandshakeOutcome::Accept;
            }
            // Not an event: devices looking for their sponsor ask everyone.
            tracing::debug!(peer = %device.short(), "refused pairing, no window is open");
            return AfterHandshakeOutcome::Reject {
                error_code: pairing::close_code::NOT_OPEN.into(),
                reason: b"no pairing window".to_vec(),
            };
        }
        let is_sync = [SYNC_ALPN, v2::SYNC_ALPN].contains(&connection.alpn());
        if is_sync && self.gate.allows(&device, side) {
            return AfterHandshakeOutcome::Accept;
        }
        if !self.gate.knows(&device) {
            // Never wait here: strangers must not be able to stall the endpoint.
            let _ = self.events.try_send(NetEvent::NonMemberRejected(device));
        }
        AfterHandshakeOutcome::Reject {
            error_code: close_code::NOT_MEMBER.into(),
            reason: b"not a member".to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMBER: DeviceId = DeviceId::from_bytes([1; 32]);
    const STRANGER: DeviceId = DeviceId::from_bytes([2; 32]);

    #[test]
    fn invariant_s3_gate_admits_only_listed_devices() {
        let gate = Gate::default();
        assert!(!gate.allows(&MEMBER, Side::Client));
        gate.set(&Peers {
            devices: vec![MEMBER.into()],
            accept_incoming: true,
        });
        for side in [Side::Client, Side::Server] {
            assert!(gate.allows(&MEMBER, side));
            assert!(!gate.allows(&STRANGER, side));
        }
    }

    #[test]
    fn a_device_without_a_group_can_dial_but_not_be_dialed() {
        let gate = Gate::default();
        gate.set(&Peers {
            devices: vec![MEMBER.into()],
            accept_incoming: false,
        });
        assert!(gate.allows(&MEMBER, Side::Client));
        assert!(!gate.allows(&MEMBER, Side::Server));
        assert!(gate.knows(&MEMBER));
        assert!(!gate.knows(&STRANGER));
    }
}
