//! What only the program around us can know about the network. Android tells it to apps, but not
//! to code like that of iroh, which finds it out by itself on other systems.

use std::{
    collections::BTreeSet,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use iroh::{
    Endpoint, EndpointId,
    address_lookup::{AddressLookup, EndpointData, Error as LookupError, Item},
    dns::{self, BoxIter, DnsError, DnsResolver, NameserverConfig, Resolver, TxtRecordData},
};
use iroh_mdns_address_lookup::MdnsAddressLookup;
use rclinc_core::DeviceId;
use tokio::sync::watch;

use crate::{
    config::{build_mdns, follow_mdns},
    pairing::Nearby,
};

/// The resolver gives up earlier by itself.
const LOOKUP_PATIENCE: Duration = Duration::from_secs(30);

/// Takes what the system says about the network. Clones are the same one. Somebody has to call
/// [`SystemNetwork::changed`] whenever the system says something new.
#[derive(Debug, Clone, Default)]
pub struct SystemNetwork(watch::Sender<Vec<SocketAddr>>);

impl SystemNetwork {
    /// There is another network, or none any more, or it has other servers for names. These are
    /// its servers now. If there are none, iroh uses public ones.
    pub fn changed(&self, nameservers: Vec<SocketAddr>) {
        // Also wakes up those who wait if the servers are the same as before.
        self.0.send_replace(nameservers);
    }

    /// Asks the servers of the present network.
    pub(crate) fn resolver(&self) -> DnsResolver {
        DnsResolver::custom(SystemResolver::new(self.clone()))
    }

    /// Passes on every change until nobody has this any more.
    pub(crate) async fn follow(
        self,
        endpoint: Endpoint,
        hurry: watch::Sender<()>,
        mdns: Option<Mdns>,
    ) {
        let mut changes = self.0.subscribe();
        drop(self);
        while changes.changed().await.is_ok() {
            tracing::info!("the network has changed");
            endpoint.network_change().await;
            if let Some(mdns) = &mdns {
                mdns.renew(endpoint.id()).await;
            }
            // Devices may be within reach again, and nobody wants to wait for the next attempt.
            hurry.send_replace(());
        }
    }
}

/// Asks the servers that the system has named the last time.
#[derive(Debug)]
struct SystemResolver {
    system: SystemNetwork,
    servers: DnsResolver,
}

impl SystemResolver {
    fn new(system: SystemNetwork) -> Self {
        let servers = system.0.borrow().clone();
        let servers = servers
            .into_iter()
            .map(|server| NameserverConfig::udp(server.ip()).with_port(server.port()));
        let servers = dns::Builder::default().add_nameserver_configs(servers);
        Self {
            system,
            servers: servers.build(),
        }
    }
}

impl Resolver for SystemResolver {
    fn lookup_ipv4(&self, host: String) -> Soon<BoxIter<Ipv4Addr>> {
        let servers = self.servers.clone();
        Box::pin(async move {
            let found = servers.lookup_ipv4(host, LOOKUP_PATIENCE).await?;
            let found: Vec<_> = found
                .filter_map(|address| match address {
                    std::net::IpAddr::V4(address) => Some(address),
                    std::net::IpAddr::V6(_) => None,
                })
                .collect();
            Ok(Box::new(found.into_iter()) as _)
        })
    }

    fn lookup_ipv6(&self, host: String) -> Soon<BoxIter<Ipv6Addr>> {
        let servers = self.servers.clone();
        Box::pin(async move {
            let found = servers.lookup_ipv6(host, LOOKUP_PATIENCE).await?;
            let found: Vec<_> = found
                .filter_map(|address| match address {
                    std::net::IpAddr::V6(address) => Some(address),
                    std::net::IpAddr::V4(_) => None,
                })
                .collect();
            Ok(Box::new(found.into_iter()) as _)
        })
    }

    fn lookup_txt(&self, host: String) -> Soon<BoxIter<TxtRecordData>> {
        let servers = self.servers.clone();
        Box::pin(async move {
            let found = servers.lookup_txt(host, LOOKUP_PATIENCE).await?;
            let found: Vec<_> = found.collect();
            Ok(Box::new(found.into_iter()) as _)
        })
    }

    fn clear_cache(&self) {
        self.servers.clear_cache();
    }

    fn reset(&self) -> Box<dyn Resolver> {
        Box::new(Self::new(self.system.clone()))
    }
}

type Soon<T> = std::pin::Pin<Box<dyn Future<Output = Result<T, DnsError>> + Send>>;

/// Looks for devices on the local network, and starts over if that is another one. It only
/// listens on the network that was there when it was started.
#[derive(Debug, Clone)]
pub(crate) struct Mdns {
    inside: Arc<Mutex<Inside>>,
    nearby: Arc<watch::Sender<BTreeSet<DeviceId>>>,
}

#[derive(Debug, Default)]
struct Inside {
    service: Option<MdnsAddressLookup>,
    /// What others should know about this device.
    published: Option<EndpointData>,
}

impl Mdns {
    /// Starts if there is a network, or else as soon as there is one.
    pub(crate) async fn start(endpoint: &Endpoint) -> Result<(Self, Nearby), String> {
        let (sender, nearby) = watch::channel(BTreeSet::new());
        let mdns = Self {
            inside: Arc::default(),
            nearby: Arc::new(sender),
        };
        mdns.renew(endpoint.id()).await;
        let services = endpoint.address_lookup();
        let services = services.map_err(|error| error.to_string())?;
        services.add(mdns.clone());
        Ok((mdns, nearby))
    }

    async fn renew(&self, id: EndpointId) {
        // Before there is a new one, which would find the same port in use.
        self.lock().service = None;
        self.nearby.send_replace(BTreeSet::new());
        match build_mdns(id) {
            Ok(service) => {
                follow_mdns(&service, self.nearby.clone()).await;
                let mut inside = self.lock();
                if let Some(data) = &inside.published {
                    service.publish(data);
                }
                inside.service = Some(service);
            }
            Err(problem) => {
                tracing::info!("cannot look for devices on this network: {problem}");
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AddressLookup for Mdns {
    fn publish(&self, data: &EndpointData) {
        let mut inside = self.lock();
        inside.published = Some(data.clone());
        if let Some(service) = &inside.service {
            service.publish(data);
        }
    }

    fn resolve(&self, id: EndpointId) -> Option<BoxStream<Result<Item, LookupError>>> {
        self.lock().service.as_ref()?.resolve(id)
    }
}

type BoxStream<T> = std::pin::Pin<Box<dyn tokio_stream::Stream<Item = T> + Send>>;

#[cfg(test)]
mod tests {
    use tokio::net::UdpSocket;

    use super::*;

    /// Answers every question for an IPv4 address with this one.
    async fn nameserver(answer: [u8; 4]) -> SocketAddr {
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let address = socket.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buffer = [0; 512];
            while let Ok((length, from)) = socket.recv_from(&mut buffer).await {
                // The header, and the only question: a name, its type and its class.
                let name = buffer[12..length].iter().position(|byte| *byte == 0);
                let question = &buffer[12..12 + name.unwrap() + 5];
                let mut reply = buffer[..2].to_vec();
                reply.extend([0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0]);
                reply.extend(question);
                reply.extend([0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
                reply.extend(answer);
                let _ = socket.send_to(&reply, from).await;
            }
        });
        address
    }

    async fn find(resolver: &DnsResolver) -> Vec<String> {
        let found = resolver.lookup_ipv4("relay.example", Duration::from_secs(10));
        found.await.unwrap().map(|ip| ip.to_string()).collect()
    }

    #[tokio::test]
    async fn names_are_looked_up_where_the_present_network_says() {
        let system = SystemNetwork::default();
        system.changed(vec![nameserver([10, 0, 0, 1]).await]);
        let resolver = system.resolver();
        assert_eq!(find(&resolver).await, ["10.0.0.1"]);
        system.changed(vec![nameserver([10, 0, 0, 2]).await]);
        // iroh does this whenever it learns of another network.
        resolver.reset();
        assert_eq!(find(&resolver).await, ["10.0.0.2"]);
    }
}
