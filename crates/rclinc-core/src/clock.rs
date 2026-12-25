//! Lamport time, the ordering every replica agrees on.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::DeviceId;

/// A Lamport timestamp. Orders by counter first and by device id second, and
/// doubles as the unique id of whatever carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LamportTs {
    /// Logical time.
    pub counter: u64,
    /// The device that created the timestamp; breaks ties.
    pub device: DeviceId,
}

/// The clock reached `u64::MAX` and has no timestamps left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the logical clock is exhausted")]
pub struct ClockExhausted;

/// The local Lamport clock. It never moves backwards and never wraps around.
///
/// Counters from other devices are accepted whatever their value. A limit
/// relative to the own counter would make honest members refuse each other: one
/// that accepted a value just below the limit is itself beyond the limit of
/// those lagging behind. A malicious member can therefore use up the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LamportClock(u64);

impl LamportClock {
    /// Resumes from a stored counter.
    pub fn new(counter: u64) -> Self {
        Self(counter)
    }

    /// The highest counter seen so far.
    pub fn counter(&self) -> u64 {
        self.0
    }

    /// Advances the clock for a new local event.
    pub fn tick(&mut self, device: DeviceId) -> Result<LamportTs, ClockExhausted> {
        self.0 = self.0.checked_add(1).ok_or(ClockExhausted)?;
        Ok(LamportTs {
            counter: self.0,
            device,
        })
    }

    /// Catches up with a counter received from another device.
    pub fn observe(&mut self, counter: u64) {
        self.0 = self.0.max(counter);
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
        clock.observe(u64::MAX - 1);
        assert_eq!(clock.tick(LOW).unwrap().counter, u64::MAX);
        assert_eq!(clock.tick(LOW), Err(ClockExhausted));
        assert_eq!(clock.counter(), u64::MAX);
    }
}
