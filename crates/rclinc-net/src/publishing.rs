//! Whether this device can register with the public DNS service.
//!
//! iroh 1.7 does this in the background and offers no way to ask how it went, but it logs
//! every attempt. [`PublicDns`] reads those messages. Whether they are still the same is
//! tested with the real thing at the end of this file.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, filter::filter_fn, layer::Context, registry::LookupSpan};

/// The part of iroh that registers.
const SOURCE: &str = "iroh::address_lookup::pkarr";
const FAILED: &str = "Failed to publish to pkarr";
const SUCCEEDED: &str = "Published endpoint info to pkarr";

/// So many failures in a row are not a coincidence. iroh waits a second longer after each.
const FAILURES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Unknown,
    Reached,
    /// After so many attempts in a row.
    Failed(u32),
}

/// Learns from the log of iroh whether the public DNS service can be reached. There can be
/// only one for all endpoints of a process, because the messages do not say whose they are.
#[derive(Debug, Clone, Default)]
pub struct PublicDns(Arc<Mutex<State>>);

impl PublicDns {
    /// Whether this device could register, or `None` as long as that is not clear.
    pub fn is_reached(&self) -> Option<bool> {
        match *self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            State::Reached => Some(true),
            State::Failed(FAILURES..) => Some(false),
            State::Unknown | State::Failed(_) => None,
        }
    }

    /// Has to be part of the subscriber of the process. It sees messages that are not in
    /// the log, and takes nothing from them but which one it is.
    pub fn layer<S>(&self) -> impl Layer<S> + Send + Sync + use<S>
    where
        S: Subscriber + for<'span> LookupSpan<'span>,
    {
        let is_relevant = |metadata: &Metadata<'_>| {
            let level = *metadata.level();
            metadata.is_event()
                && metadata.target() == SOURCE
                && (level == Level::WARN || level == Level::TRACE)
        };
        Watcher(self.clone()).with_filter(filter_fn(is_relevant))
    }

    fn note(&self, message: &str) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *state = match (message, *state) {
            (SUCCEEDED, _) => State::Reached,
            (FAILED, State::Failed(before)) => State::Failed(before.saturating_add(1)),
            (FAILED, _) => State::Failed(1),
            _ => return,
        };
    }
}

struct Watcher(PublicDns);

impl<S: Subscriber> Layer<S> for Watcher {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        struct Message(String);
        impl Visit for Message {
            fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
                if field.name() == "message" {
                    self.0 = format!("{value:?}");
                }
            }
        }
        let mut message = Message(String::new());
        event.record(&mut message);
        self.0.note(&message.0);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rclinc_core::DeviceKey;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::{sleep, timeout},
    };
    use tracing_subscriber::layer::SubscriberExt;

    use super::*;
    use crate::{MemoryLookup, NetConfig, Network};

    #[test]
    fn a_single_failure_says_nothing() {
        let dns = PublicDns::default();
        assert_eq!(dns.is_reached(), None);
        for expected in [None, None, Some(false), Some(false)] {
            dns.note(FAILED);
            assert_eq!(dns.is_reached(), expected);
        }
        dns.note("something else");
        assert_eq!(dns.is_reached(), Some(false));
        dns.note(SUCCEEDED);
        assert_eq!(dns.is_reached(), Some(true));
        dns.note(FAILED);
        assert_eq!(dns.is_reached(), None);
    }

    /// Fails if a new version of iroh uses other words. Only uses this computer.
    #[tokio::test]
    async fn iroh_still_says_whether_it_could_register() {
        let dns = PublicDns::default();
        let subscriber = tracing_subscriber::registry().with(dns.layer());
        let _guard = tracing::subscriber::set_default(subscriber);
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let config = NetConfig {
            dns: true,
            dns_server: Some(format!("http://{address}/pkarr")),
            public_dns: dns.clone(),
            ..NetConfig::loopback(MemoryLookup::new())
        };
        let becomes = async |expected| {
            let wait = async {
                while dns.is_reached() != expected {
                    sleep(Duration::from_millis(20)).await;
                }
            };
            let waited = timeout(Duration::from_secs(30), wait).await;
            assert!(waited.is_ok(), "{:?} instead of {expected:?}", dns.0);
        };
        // Nobody listens there any more.
        drop(server);
        let key = DeviceKey::from_bytes(&[1; 32]);
        let (network, _events) = Network::start(&key, &config).await.unwrap();
        becomes(Some(false)).await;

        // Now somebody does, and accepts everything.
        let server = TcpListener::bind(address).await.unwrap();
        let answer = tokio::spawn(async move {
            loop {
                let (mut stream, _) = server.accept().await.unwrap();
                let mut request = [0; 4096];
                assert!(stream.read(&mut request).await.unwrap() > 0);
                assert!(request.starts_with(b"PUT /pkarr/"));
                let ok = b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n";
                stream.write_all(ok).await.unwrap();
            }
        });
        becomes(Some(true)).await;
        assert!(!answer.is_finished());
        answer.abort();
        network.shutdown().await;
    }
}
