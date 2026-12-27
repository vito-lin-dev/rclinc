//! How often the user may be disturbed.

use std::{collections::VecDeque, ops::Add, time::Duration};

/// No more than this many notices within [`WINDOW`].
const LIMIT: usize = 5;

/// See [`LIMIT`].
const WINDOW: Duration = Duration::from_secs(60);

/// Lets only so many notices through and counts the rest, for one that sums them up. `T` is
/// a point in time, in whatever way the caller measures it.
#[derive(Debug, Clone)]
pub struct Limiter<T> {
    /// When the last ones were let through, oldest first.
    sent: VecDeque<T>,
    held_back: usize,
}

// Not derived, because points in time have no default.
impl<T> Default for Limiter<T> {
    fn default() -> Self {
        Self {
            sent: VecDeque::new(),
            held_back: 0,
        }
    }
}

impl<T: Copy + Ord + Add<Duration, Output = T>> Limiter<T> {
    /// Whether a notice may be shown now. Otherwise it only counts.
    pub fn offer(&mut self, now: T) -> bool {
        // What is held back already comes first.
        if self.held_back > 0 || self.free_at().is_some_and(|time| now < time) {
            self.held_back += 1;
            return false;
        }
        self.count(now);
        true
    }

    /// When [`Self::summary`] will have something.
    pub fn summary_at(&self) -> Option<T> {
        self.free_at().filter(|_| self.held_back > 0)
    }

    /// How many were held back, once there is room for one notice about all of them.
    pub fn summary(&mut self, now: T) -> Option<usize> {
        self.summary_at().filter(|time| *time <= now)?;
        self.count(now);
        Some(std::mem::take(&mut self.held_back))
    }

    /// When the next notice may be shown, if there is anything to wait for.
    fn free_at(&self) -> Option<T> {
        let oldest = self.sent.front().filter(|_| self.sent.len() == LIMIT);
        oldest.map(|time| *time + WINDOW)
    }

    fn count(&mut self, now: T) {
        if self.sent.len() == LIMIT {
            self.sent.pop_front();
        }
        self.sent.push_back(now);
    }
}
