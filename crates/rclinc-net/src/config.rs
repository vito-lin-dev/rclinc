//! What the endpoint is allowed to use to find and reach other devices.

use std::{collections::BTreeSet, net::SocketAddr, sync::Arc};

use iroh::{
    Endpoint, EndpointId, RelayMode, RelayUrl, SecretKey,
    address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver, memory::MemoryLookup},
    endpoint::{Builder, PortmapperConfig, QuicTransportConfig, presets},
};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use rclinc_core::{DeviceId, DeviceKey};
use thiserror::Error;
use tokio::sync::watch;
use tokio_stream::StreamExt;

use crate::{PublicDns, SystemNetwork, images::MAX_STREAMS, pairing::Nearby};

/// Name under which devices announce themselves on the local network.
const MDNS_SERVICE: &str = "rclinc";

/// Which relay servers to use when no direct connection is possible.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RelayChoice {
    /// The public relays run by number 0.
    #[default]
    Default,
    /// No relay; only direct connections.
    Disabled,
    /// Self-hosted relays.
    Custom(Vec<RelayUrl>),
}

impl RelayChoice {
    fn mode(&self) -> RelayMode {
        match self {
            Self::Default => iroh::endpoint::default_relay_mode(),
            Self::Disabled => RelayMode::Disabled,
            Self::Custom(urls) => RelayMode::custom(urls.iter().cloned()),
        }
    }

    /// The relays every member uses, which is only known of self-hosted ones.
    pub(crate) fn own(&self) -> &[RelayUrl] {
        match self {
            Self::Custom(urls) => urls,
            Self::Default | Self::Disabled => &[],
        }
    }
}

/// Settings of the endpoint.
#[derive(Debug, Clone)]
pub struct NetConfig {
    /// Announce this device on the local network and look for others there.
    pub mdns: bool,
    /// Publish and look up addresses through number 0's DNS service.
    pub dns: bool,
    /// Another server for that, for tests. There is no setting for it.
    pub dns_server: Option<String>,
    /// Where [`Network::public_dns`](crate::Network::public_dns) gets its knowledge from.
    pub public_dns: PublicDns,
    /// Relays to fall back to.
    pub relay: RelayChoice,
    /// Bind only this address instead of all interfaces.
    pub bind: Option<SocketAddr>,
    /// Addresses known in advance.
    pub known_addresses: Option<MemoryLookup>,
    /// Speak only the first version of the sync protocol, like rclinc 0.1. For tests; there is no
    /// setting for it.
    pub only_first_version: bool,
    /// What the system says about the network, where nobody can find it out without help: on
    /// Android.
    pub system: Option<SystemNetwork>,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            mdns: true,
            dns: true,
            dns_server: None,
            public_dns: PublicDns::default(),
            relay: RelayChoice::Default,
            bind: None,
            known_addresses: None,
            only_first_version: false,
            system: None,
        }
    }
}

impl NetConfig {
    /// Talks to nothing outside this machine. Peers have to be listed in
    /// `known_addresses`.
    pub fn loopback(known_addresses: MemoryLookup) -> Self {
        Self {
            mdns: false,
            dns: false,
            dns_server: None,
            public_dns: PublicDns::default(),
            relay: RelayChoice::Disabled,
            bind: Some(SocketAddr::from(([127, 0, 0, 1], 0))),
            known_addresses: Some(known_addresses),
            only_first_version: false,
            system: None,
        }
    }

    /// Prepares an endpoint for `key`.
    pub(crate) fn endpoint(&self, key: &DeviceKey) -> Result<Builder, NetError> {
        // Each stream may take up memory with what has arrived on it and nobody has read.
        let transport = QuicTransportConfig::builder()
            .max_concurrent_bidi_streams(MAX_STREAMS.into())
            .max_concurrent_uni_streams(0_u32.into())
            .build();
        let mut builder = Endpoint::builder(presets::Minimal)
            .secret_key(SecretKey::from_bytes(&key.to_bytes()))
            .transport_config(transport)
            .relay_mode(self.relay.mode());
        if let Some(system) = &self.system {
            builder = builder.dns_resolver(system.resolver());
        }
        match &self.dns_server {
            _ if !self.dns => {}
            Some(server) => {
                let wrong = |error| NetError::Start(format!("{server}: {error}"));
                builder = builder
                    .address_lookup(PkarrPublisher::builder(server.parse().map_err(wrong)?))
                    .address_lookup(PkarrResolver::builder(server.parse().map_err(wrong)?));
            }
            None => {
                builder = builder
                    .address_lookup(PkarrPublisher::n0_dns())
                    .address_lookup(PkarrResolver::n0_dns())
                    .address_lookup(DnsAddressLookup::n0_dns());
            }
        }
        if let Some(known) = &self.known_addresses {
            builder = builder.address_lookup(known.clone());
        }
        if let Some(address) = self.bind {
            builder = builder
                .clear_ip_transports()
                .bind_addr(address)
                .map_err(|error| NetError::Start(error.to_string()))?;
            if address.ip().is_loopback() {
                // Asking the router for a port mapping would be pointless.
                builder = builder.portmapper_config(PortmapperConfig::Disabled);
            }
        }
        Ok(builder)
    }
}

/// Starts announcing and looking for devices on the local network. The own
/// service name keeps other iroh programs out of the results.
pub(crate) async fn start_mdns(endpoint: &Endpoint) -> Result<Nearby, String> {
    let mdns = build_mdns(endpoint.id())?;
    let services = endpoint
        .address_lookup()
        .map_err(|error| error.to_string())?;
    services.add(mdns.clone());

    let (sender, nearby) = watch::channel(BTreeSet::new());
    follow_mdns(&mdns, Arc::new(sender)).await;
    Ok(nearby)
}

pub(crate) fn build_mdns(id: EndpointId) -> Result<MdnsAddressLookup, String> {
    let mdns = MdnsAddressLookup::builder().service_name(MDNS_SERVICE);
    mdns.build(id).map_err(|error| error.to_string())
}

/// Keeps track of who is there as long as this one is used.
pub(crate) async fn follow_mdns(
    mdns: &MdnsAddressLookup,
    sender: Arc<watch::Sender<BTreeSet<DeviceId>>>,
) {
    let mut events = mdns.subscribe().await;
    tokio::spawn(async move {
        // Ends when nobody wants to know any more or the endpoint is gone.
        while let Some(event) = events.next().await {
            note_nearby(&sender, &event);
            if sender.is_closed() {
                break;
            }
        }
    });
}

fn note_nearby(nearby: &watch::Sender<BTreeSet<DeviceId>>, event: &DiscoveryEvent) {
    let device = |id: &EndpointId| DeviceId::from_bytes(*id.as_bytes());
    nearby.send_if_modified(|nearby| match event {
        DiscoveryEvent::Discovered { endpoint_info, .. } => {
            nearby.insert(device(&endpoint_info.endpoint_id))
        }
        DiscoveryEvent::Expired { endpoint_id } => nearby.remove(&device(endpoint_id)),
        _ => false,
    });
}

/// The network could not be started.
#[derive(Debug, Error)]
pub enum NetError {
    /// The endpoint could not be created.
    #[error("cannot start the network endpoint: {0}")]
    Start(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Number of address lookup services an endpoint ends up with. Only for
    /// settings without DNS, which would publish addresses.
    async fn lookup_services(config: &NetConfig) -> usize {
        assert!(!config.dns);
        let key = DeviceKey::from_bytes(&[1; 32]);
        let endpoint = config.endpoint(&key).unwrap().bind().await.unwrap();
        let count = endpoint.address_lookup().unwrap().len();
        endpoint.close().await;
        count
    }

    #[tokio::test]
    async fn only_the_configured_lookup_services_are_active() {
        let known = NetConfig::loopback(MemoryLookup::new());
        assert_eq!(lookup_services(&known).await, 1);
        let nothing = NetConfig {
            known_addresses: None,
            ..known
        };
        assert_eq!(lookup_services(&nothing).await, 0);
    }

    #[test]
    fn nearby_devices_come_and_go() {
        let id = EndpointId::from(SecretKey::from_bytes(&[1; 32]).public());
        let device = DeviceId::from_bytes(*id.as_bytes());
        let (sender, mut nearby) = watch::channel(BTreeSet::new());
        let found = DiscoveryEvent::Discovered {
            endpoint_info: iroh::address_lookup::EndpointInfo::new(id),
            last_updated: None,
        };
        note_nearby(&sender, &found);
        assert_eq!(*nearby.borrow_and_update(), BTreeSet::from([device]));
        note_nearby(&sender, &found);
        assert!(!nearby.has_changed().unwrap());
        note_nearby(&sender, &DiscoveryEvent::Expired { endpoint_id: id });
        assert!(nearby.borrow_and_update().is_empty());
    }

    #[test]
    fn relay_choices_become_relay_modes() {
        let url: RelayUrl = "https://relay.example".parse().unwrap();
        let custom = RelayChoice::Custom(vec![url.clone()]);
        assert!(custom.mode().relay_map().contains(&url));
        assert!(RelayChoice::Disabled.mode().relay_map().is_empty());
        assert!(!RelayChoice::Default.mode().relay_map().is_empty());
    }
}
