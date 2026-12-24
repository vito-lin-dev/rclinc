//! What the endpoint is allowed to use to find and reach other devices.

use std::net::SocketAddr;

use iroh::{
    Endpoint, RelayMode, RelayUrl, SecretKey,
    address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver, memory::MemoryLookup},
    endpoint::{Builder, PortmapperConfig, presets},
};
use rclinc_core::DeviceKey;
use thiserror::Error;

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
}

/// Settings of the endpoint.
#[derive(Debug, Clone)]
pub struct NetConfig {
    /// Publish and look up addresses through number 0's DNS service.
    pub dns: bool,
    /// Relays to fall back to.
    pub relay: RelayChoice,
    /// Bind only this address instead of all interfaces.
    pub bind: Option<SocketAddr>,
    /// Addresses known in advance.
    pub known_addresses: Option<MemoryLookup>,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            dns: true,
            relay: RelayChoice::Default,
            bind: None,
            known_addresses: None,
        }
    }
}

impl NetConfig {
    /// Talks to nothing outside this machine. Peers have to be listed in
    /// `known_addresses`.
    pub fn loopback(known_addresses: MemoryLookup) -> Self {
        Self {
            dns: false,
            relay: RelayChoice::Disabled,
            bind: Some(SocketAddr::from(([127, 0, 0, 1], 0))),
            known_addresses: Some(known_addresses),
        }
    }

    /// Prepares an endpoint for `key`.
    pub(crate) fn endpoint(&self, key: &DeviceKey) -> Result<Builder, NetError> {
        let mut builder = Endpoint::builder(presets::Minimal)
            .secret_key(SecretKey::from_bytes(&key.to_bytes()))
            .relay_mode(self.relay.mode());
        if self.dns {
            builder = builder
                .address_lookup(PkarrPublisher::n0_dns())
                .address_lookup(PkarrResolver::n0_dns())
                .address_lookup(DnsAddressLookup::n0_dns());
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

/// The network could not be started.
#[derive(Debug, Error)]
pub enum NetError {
    /// The endpoint could not be created.
    #[error("cannot start the network endpoint: {0}")]
    Start(String),
}
