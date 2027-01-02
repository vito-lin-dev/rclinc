//! What the program logs.
//!
//! Clipboard text must never get into the log, at any level (S2). Our own code
//! takes care of that by itself. Other libraries do not know what is confidential:
//! at the level `TRACE`, `noq_proto` writes whole frames with the data in them. So
//! whatever `RCLINC_LOG` asks for, libraries get no further than `INFO`, or `DEBUG`
//! if the user insists.

use anyhow::bail;
use tracing::{Level, Metadata, Subscriber};
use tracing_subscriber::{
    EnvFilter, Layer,
    filter::{FilterExt, filter_fn},
    fmt::{self, MakeWriter},
    layer::SubscriberExt,
    registry,
    registry::LookupSpan,
};

use crate::Repetitions;

/// What to log unless the user says otherwise. iroh warns about every connection
/// we refuse; those that matter are in our own events.
const DEFAULT: &str =
    "warn,rclinc_daemon=info,rclinc_node=info,rclinc_net=info,iroh::protocol=error";

/// Environment variable with filter rules.
const RULES: &str = "RCLINC_LOG";

/// Environment variable that lets other libraries log more.
const DEPENDENCIES: &str = "RCLINC_LOG_DEPENDENCIES";

/// The user has to know this before passing the log on.
pub const WARNING: &str = "this log contains debug messages of other libraries, because \
                       RCLINC_LOG_DEPENDENCIES is set; check it before you share it";

/// What the user wants to see in the log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogSettings {
    /// Rules in the syntax of [`EnvFilter`]. Ignored if they make no sense.
    pub rules: Option<String>,
    /// Whether the rules may also ask for the `DEBUG` messages of other libraries.
    pub debug_dependencies: bool,
}

impl LogSettings {
    /// Reads the environment variables through `variable`.
    pub fn from_variables(
        variable: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> anyhow::Result<Self> {
        let debug_dependencies = match variable(DEPENDENCIES) {
            None => false,
            Some(value) if value == "debug" => true,
            Some(value) => bail!(
                "{DEPENDENCIES} is {value:?}, but the only possible value is \"debug\"; \
                 correct or unset it"
            ),
        };
        Ok(Self {
            rules: variable(RULES).and_then(|rules| rules.into_string().ok()),
            debug_dependencies,
        })
    }

    /// Creates the log. Nothing that is left out here can be turned on elsewhere.
    /// Without `repetitions`, repeated messages are not left out.
    pub fn subscriber<W>(
        &self,
        writer: W,
        with_colours: bool,
        repetitions: Option<Repetitions>,
    ) -> impl Subscriber + for<'span> LookupSpan<'span> + Send + Sync + use<W>
    where
        W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
    {
        let rules = self.rules.as_deref().map(with_node);
        let mut rules = rules
            .and_then(|rules| EnvFilter::try_new(rules).ok())
            .unwrap_or_else(|| EnvFilter::new(DEFAULT));
        // Warnings about the log itself must get through, whatever the rules say.
        for rule in [
            concat!(module_path!(), "=warn"),
            "rclinc_node::repetition=warn",
        ] {
            if let Ok(rule) = rule.parse() {
                rules = rules.add_directive(rule);
            }
        }
        let highest = match self.debug_dependencies {
            true => Level::DEBUG,
            false => Level::INFO,
        };
        let limit = filter_fn(move |metadata| is_ours(metadata) || *metadata.level() <= highest);
        // Only for the log. Others may look at what does not get into it.
        let lines = fmt::layer().with_writer(writer).with_ansi(with_colours);
        registry().with(lines.with_filter(rules.and(limit).and(repetitions)))
    }

    /// What every log file has to start with.
    pub fn heading(&self) -> Option<&'static str> {
        self.debug_dependencies.then_some(WARNING)
    }

    /// Warns in the log and on standard error if it can contain more than usual.
    pub fn warn(&self) {
        if self.debug_dependencies {
            tracing::warn!("{WARNING}");
            eprintln!("warning: {WARNING}");
        }
    }
}

/// The node used to be a part of the daemon. Rules for the daemon still include it, unless there
/// are some for the node.
fn with_node(rules: &str) -> String {
    let mut all = rules.to_owned();
    if !rules.contains("rclinc_node") {
        for rule in rules.split(',') {
            if let Some(rest) = rule.trim().strip_prefix("rclinc_daemon") {
                all.push_str(",rclinc_node");
                all.push_str(rest);
            }
        }
    }
    all
}

pub(crate) fn is_ours(metadata: &Metadata<'_>) -> bool {
    metadata.target().starts_with("rclinc")
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        sync::{Arc, Mutex},
        time::Duration,
    };

    use super::*;

    const PERIOD: Duration = Duration::from_secs(60);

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

    /// Rules that ask for as much as possible from other libraries.
    const GREEDY: [&str; 6] = [
        "trace",
        "debug",
        "iroh=debug",
        "iroh=trace,noq_proto=trace",
        "noq_proto::connection=trace,iroh::socket=debug",
        "warn,noq_proto=trace,iroh=debug,rclinc_net=trace",
    ];

    /// What gets into the log with these settings.
    fn log(rules: Option<&str>, debug_dependencies: bool) -> String {
        let settings = LogSettings {
            rules: rules.map(str::to_owned),
            debug_dependencies,
        };
        let memory = Memory::default();
        let writer = memory.clone();
        let subscriber = settings.subscriber(move || writer.clone(), false, None);
        tracing::subscriber::with_default(subscriber, || {
            settings.warn();
            tracing::trace!(target: "noq_proto::connection", "foreign trace");
            tracing::debug!(target: "noq_proto::connection", "foreign debug");
            tracing::trace!(target: "iroh::socket", "foreign trace");
            tracing::debug!(target: "iroh::socket", "foreign debug");
            tracing::info!(target: "iroh::socket", "foreign info");
            tracing::trace!(target: "rclinc_net::connection", "own trace");
            tracing::info!(target: "rclinc_daemon::daemon", "own info");
        });
        let bytes = memory.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn invariant_s2_no_setting_makes_libraries_dump_their_data() {
        for rules in GREEDY {
            for debug_dependencies in [false, true] {
                let log = log(Some(rules), debug_dependencies);
                assert!(!log.contains("foreign trace"), "{rules}: {log}");
            }
        }
    }

    #[test]
    fn libraries_show_debug_messages_only_if_the_user_insists() {
        for rules in GREEDY {
            let usual = log(Some(rules), false);
            assert!(!usual.contains("foreign debug"), "{rules}: {usual}");
            let insisting = log(Some(rules), true);
            assert!(insisting.contains("foreign debug"), "{rules}: {insisting}");
        }
        // The limit is not for our own messages, and lets INFO pass.
        let all = log(Some("trace"), false);
        assert!(all.contains("own trace") && all.contains("foreign info"));
    }

    #[test]
    fn rules_for_the_daemon_include_the_node() {
        for (rules, expected) in [
            ("debug", "debug"),
            (
                "info, rclinc_daemon=debug",
                "info, rclinc_daemon=debug,rclinc_node=debug",
            ),
            (
                "rclinc_daemon::events=off,warn",
                "rclinc_daemon::events=off,warn,rclinc_node::events=off",
            ),
            (
                "rclinc_daemon=off,rclinc_node=info",
                "rclinc_daemon=off,rclinc_node=info",
            ),
        ] {
            assert_eq!(with_node(rules), expected);
        }
    }

    #[test]
    fn the_first_line_warns_about_debug_messages_of_libraries() {
        for rules in [None, Some("trace"), Some("off"), Some("error,iroh=debug")] {
            let warned = log(rules, true);
            let first = warned.lines().next().unwrap();
            assert!(first.contains("check it before you share it"), "{warned}");
            assert!(!log(rules, false).contains("share"));
        }
    }

    /// A clock that the test moves, and what is logged with it.
    fn repeat(test: impl FnOnce(&Mutex<Duration>, &Repetitions)) -> Vec<String> {
        let now = Arc::new(Mutex::new(Duration::ZERO));
        let clock = now.clone();
        let repetitions = Repetitions::new(move || *clock.lock().unwrap());
        let settings = LogSettings {
            rules: Some("info".to_owned()),
            debug_dependencies: true,
        };
        let memory = Memory::default();
        let writer = memory.clone();
        let writer = move || writer.clone();
        let subscriber = settings.subscriber(writer, false, Some(repetitions.clone()));
        tracing::subscriber::with_default(subscriber, || {
            settings.warn();
            test(&now, &repetitions);
        });
        let bytes = memory.0.lock().unwrap().clone();
        let text = String::from_utf8(bytes).unwrap();
        text.lines().map(str::to_owned).collect()
    }

    fn count(lines: &[String], text: &str) -> usize {
        lines.iter().filter(|line| line.contains(text)).count()
    }

    #[test]
    fn repeated_messages_of_libraries_become_one_line() {
        let lines = repeat(|now, repetitions| {
            for second in 0..200 {
                *now.lock().unwrap() = Duration::from_secs(second) * 6 / 10;
                repetitions.report();
                tracing::warn!(target: "iroh::pkarr", "no answer");
                tracing::warn!(target: "rclinc_net::network", "ours");
            }
            tracing::warn!(target: "iroh::pkarr", "something else");
            let so_far = Duration::from_secs(119);
            *now.lock().unwrap() = so_far;
            repetitions.report();
            tracing::warn!(target: "rclinc_net::network", "before the end");
            *now.lock().unwrap() = so_far + PERIOD;
            repetitions.report();
            repetitions.report();
        });
        assert!(lines[0].contains("check it before you share it"));
        // Two minutes with a hundred each.
        assert_eq!(count(&lines, "no answer"), 10);
        let line = "left out 95 more messages like the last ones of iroh::pkarr";
        assert_eq!(count(&lines, line), 2, "{lines:#?}");
        assert_eq!(count(&lines, "left out"), 2);
        assert!(count(&lines, "something else") == 1 && count(&lines, "ours") == 200);
        let place = |text: &str| lines.iter().rposition(|line| line.contains(text));
        assert!(place(line) > place("before the end"));
        let first = lines
            .iter()
            .position(|line| line.contains(line_start(line)));
        assert!(first < place("no answer"), "at the end of the first minute");
    }

    fn line_start(line: &str) -> &str {
        &line[..20]
    }

    /// Even if nobody has asked for a report in between, and when the daemon ends.
    #[test]
    fn nothing_is_left_out_without_saying_so() {
        let lines = repeat(|now, repetitions| {
            for minute in 0..3 {
                *now.lock().unwrap() = PERIOD * minute;
                for _ in 0..7 {
                    tracing::warn!(target: "iroh::pkarr", "no answer");
                }
            }
            repetitions.report_all();
        });
        assert_eq!(count(&lines, "no answer"), 15);
        assert_eq!(count(&lines, "left out 2 more messages"), 3);
    }

    #[test]
    fn mistakes_in_the_rules_lead_to_the_default() {
        for rules in [None, Some("rclinc=nonsense")] {
            let log = log(rules, false);
            assert!(log.contains("own info"), "{log}");
            assert!(!log.contains("trace") && !log.contains("debug"), "{log}");
        }
    }

    #[test]
    fn the_only_value_for_dependencies_is_debug() {
        let read = |value: Option<&'static str>| {
            LogSettings::from_variables(|name| match name {
                RULES => Some("info".into()),
                _ => value.map(Into::into),
            })
        };
        let usual = read(None).unwrap();
        assert_eq!(usual.rules.as_deref(), Some("info"));
        assert!(!usual.debug_dependencies);
        assert!(read(Some("debug")).unwrap().debug_dependencies);
        for mistake in ["", "trace", "info", "DEBUG", "1", "iroh=debug"] {
            let error = read(Some(mistake)).unwrap_err().to_string();
            assert!(error.contains(DEPENDENCIES), "{error}");
        }
    }
}
