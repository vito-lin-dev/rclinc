//! What the program logs.
//!
//! Clipboard text must never get into the log, at any level (S2). Our own code
//! takes care of that by itself. Other libraries do not know what is confidential:
//! at the level `TRACE`, `noq_proto` writes whole frames with the data in them.

use tracing::{Level, Metadata, Subscriber};
use tracing_subscriber::{
    EnvFilter, filter::filter_fn, fmt::MakeWriter, layer::SubscriberExt, registry::LookupSpan,
};

/// What to log unless the user says otherwise. iroh warns about every connection
/// we refuse; those that matter are in our own events.
const DEFAULT: &str = "warn,rclinc_daemon=info,rclinc_net=info,iroh::protocol=error";

/// The log as the user wants it, except for what could contain clipboard text.
/// `directives` is the content of `RCLINC_LOG`; if it makes no sense, it is ignored.
pub fn subscriber<W>(
    directives: Option<&str>,
    writer: W,
    with_colours: bool,
) -> impl Subscriber + for<'span> LookupSpan<'span> + Send + Sync
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let wanted = directives.and_then(|directives| EnvFilter::try_new(directives).ok());
    tracing_subscriber::fmt()
        .with_env_filter(wanted.unwrap_or_else(|| EnvFilter::new(DEFAULT)))
        .with_writer(writer)
        .with_ansi(with_colours)
        .finish()
        .with(filter_fn(is_harmless))
}

/// Whether a message cannot contain clipboard text. No setting overrides this.
fn is_harmless(metadata: &Metadata<'_>) -> bool {
    let is_ours = metadata.target().starts_with("rclinc");
    is_ours || *metadata.level() != Level::TRACE
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        sync::{Arc, Mutex},
    };

    use super::*;

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<Vec<u8>>>);

    impl Write for Memory {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// What gets into the log with these settings.
    fn log(directives: Option<&str>) -> String {
        let memory = Memory::default();
        let writer = memory.clone();
        let subscriber = subscriber(directives, move || writer.clone(), false);
        tracing::subscriber::with_default(subscriber, || {
            tracing::trace!(target: "noq_proto::connection", "foreign trace");
            tracing::debug!(target: "noq_proto::connection", "foreign debug");
            tracing::trace!(target: "rclinc_net::connection", "own trace");
            tracing::info!(target: "rclinc_daemon::daemon", "own info");
        });
        let bytes = memory.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn invariant_s2_no_setting_makes_libraries_dump_their_data() {
        for directives in [
            "trace",
            "noq_proto=trace",
            "noq_proto::connection=trace",
            "warn,noq_proto=trace,rclinc_net=trace",
        ] {
            let log = log(Some(directives));
            assert!(!log.contains("foreign trace"), "{directives}: {log}");
            assert!(log.contains("foreign debug"), "{directives}: {log}");
        }
        assert!(log(Some("trace")).contains("own trace"));
    }

    #[test]
    fn mistakes_in_the_setting_lead_to_the_default() {
        for directives in [None, Some("rclinc=nonsense")] {
            let log = log(directives);
            assert!(log.contains("own info"), "{log}");
            assert!(!log.contains("trace") && !log.contains("debug"), "{log}");
        }
    }
}
