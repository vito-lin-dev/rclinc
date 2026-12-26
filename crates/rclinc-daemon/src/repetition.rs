//! Keeps other libraries from filling the log with the same message (D67).

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use tracing::{Event, Metadata, Subscriber, callsite::Identifier};
use tracing_subscriber::layer::{Context, Filter};

use crate::logging::is_ours;

/// How many messages from the same place get through within [`PERIOD`].
const ALLOWED: u64 = 5;

/// Counted from the first of them.
const PERIOD: Duration = Duration::from_secs(60);

/// Counts the messages of other libraries and leaves out those that repeat too often.
#[derive(Clone)]
pub struct Repetitions {
    clock: Arc<dyn Fn() -> Duration + Send + Sync>,
    counts: Arc<Mutex<Counts>>,
}

#[derive(Default)]
struct Counts {
    /// By the line of code that a message comes from.
    places: HashMap<Identifier, Count>,
    /// Module and number of messages that were left out, of periods that are over.
    ended: Vec<(&'static str, u64)>,
}

struct Count {
    since: Duration,
    messages: u64,
    module: &'static str,
}

impl Count {
    fn left_out(&self) -> Option<(&'static str, u64)> {
        let left_out = self.messages.saturating_sub(ALLOWED);
        (left_out > 0).then_some((self.module, left_out))
    }
}

impl Repetitions {
    /// `clock` tells how much time has passed since any fixed moment.
    pub fn new(clock: impl Fn() -> Duration + Send + Sync + 'static) -> Self {
        Self {
            clock: Arc::new(clock),
            counts: Arc::default(),
        }
    }

    pub(crate) fn in_real_time() -> Self {
        let start = Instant::now();
        Self::new(move || start.elapsed())
    }

    /// Writes a line about every period that is over and in which something was left out.
    /// Has to be called regularly.
    pub fn report(&self) {
        let now = (self.clock)();
        self.report_older_than(|count| now.saturating_sub(count.since) >= PERIOD);
    }

    /// The same for all that have begun.
    pub(crate) fn report_all(&self) {
        self.report_older_than(|_| true);
    }

    fn report_older_than(&self, is_over: impl Fn(&Count) -> bool) {
        let mut counts = self.lock();
        let mut lines = std::mem::take(&mut counts.ended);
        counts.places.retain(|_, count| {
            let is_over = is_over(count);
            if is_over {
                lines.extend(count.left_out());
            }
            !is_over
        });
        // Writing these comes back here.
        drop(counts);
        lines.sort_unstable();
        for (module, left_out) in lines {
            tracing::warn!("left out {left_out} more messages like the last ones of {module}");
        }
    }

    fn admit(&self, place: Identifier, module: &'static str) -> bool {
        let now = (self.clock)();
        let mut counts = self.lock();
        let new = || Count {
            since: now,
            messages: 0,
            module,
        };
        let count = counts.places.entry(place).or_insert_with(new);
        let mut ended = None;
        if now.saturating_sub(count.since) >= PERIOD {
            ended = std::mem::replace(count, new()).left_out();
        }
        count.messages += 1;
        let is_allowed = count.messages <= ALLOWED;
        counts.ended.extend(ended);
        is_allowed
    }

    fn lock(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<S: Subscriber> Filter<S> for Repetitions {
    fn enabled(&self, _metadata: &Metadata<'_>, _context: &Context<'_, S>) -> bool {
        true
    }

    /// Only asked about messages that the rules for the log let through.
    fn event_enabled(&self, event: &Event<'_>, _context: &Context<'_, S>) -> bool {
        let metadata = event.metadata();
        is_ours(metadata) || self.admit(metadata.callsite(), metadata.target())
    }
}
