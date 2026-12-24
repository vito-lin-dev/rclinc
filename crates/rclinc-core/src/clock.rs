//! Lamport time, the ordering every replica agrees on.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::DeviceId;

/// Largest counter accepted from another device or produced locally.
///
/// Without a bound a single message carrying `u64::MAX` would leave every
/// replica unable to advance its clock.
pub const MAX_COUNTER: u64 = 1 << 62;

/// A Lamport timestamp. Orders by counter first and by device id second, and
/// doubles as the unique id of whatever carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LamportTs {
    /// Logical time.
    pub counter: u64,
    /// The device that created the timestamp; breaks ties.
    pub device: DeviceId,
}

/// The clock reached [`MAX_COUNTER`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the logical clock is exhausted")]
pub struct ClockExhausted;

/// The local Lamport clock. It never moves backwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LamportClock(u64);

impl LamportClock {
    /// Resumes from a stored counter.
    pub fn new(counter: u64) -> Self {
        Self(counter.min(MAX_COUNTER))
    }

    /// The highest counter seen so far.
    pub fn counter(&self) -> u64 {
        self.0
    }

    /// Advances the clock for a new local event.
    pub fn tick(&mut self, device: DeviceId) -> Result<LamportTs, ClockExhausted> {
        if self.0 >= MAX_COUNTER {
            return Err(ClockExhausted);
        }
        self.0 += 1;
        Ok(LamportTs {
            counter: self.0,
            device,
        })
    }

    /// Catches up with a counter received from another device.
    pub fn observe(&mut self, counter: u64) {
        self.0 = self.0.max(counter.min(MAX_COUNTER));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW: DeviceId = DeviceId::from_bytes([1; 32]);
    const HIGH: DeviceId = DeviceId::from_bytes([2; 32]);

    #[test]
    fn counter_wins_over_device_and_device_breaks_ties() {
        let ts = |counter, device| LamportTs { counter, device };
        assert!(ts(2, LOW) > ts(1, HIGH));
        assert!(ts(1, HIGH) > ts(1, LOW));
    }

    #[test]
    fn tick_is_later_than_everything_observed() {
        let mut clock = LamportClock::new(3);
        clock.observe(10);
        clock.observe(5);
        assert_eq!(clock.tick(LOW).unwrap().counter, 11);
    }

    #[test]
    fn exhausted_clock_reports_an_error_instead_of_wrapping() {
        let mut clock = LamportClock::default();
        clock.observe(u64::MAX);
        assert_eq!(clock.counter(), MAX_COUNTER);
        assert_eq!(clock.tick(LOW), Err(ClockExhausted));
    }
}
