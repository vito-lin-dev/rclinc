//! Rules about connections that both ends have to apply identically.

use std::time::Duration;

use crate::DeviceId;

/// Longest pause between two connection attempts.
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);

/// Which of two connections between the same devices survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The connection that was there first.
    Existing,
    /// The connection that was just established.
    New,
}

/// Decides between two connections of `local` and `remote`, each described by
/// the device that dialed it.
///
/// The connection dialed by the smaller device id wins, so both ends keep the
/// same one without talking about it. If the same device dialed both, it has
/// given up on the first one, and the new one wins.
pub fn choose_connection(
    local: DeviceId,
    remote: DeviceId,
    existing_dialer: DeviceId,
    new_dialer: DeviceId,
) -> Keep {
    if existing_dialer != new_dialer && existing_dialer == local.min(remote) {
        Keep::Existing
    } else {
        Keep::New
    }
}

/// Pause before connection attempt number `failures + 1`: one second, doubling
/// up to [`MAX_RETRY_DELAY`].
pub fn retry_delay(failures: u32) -> Duration {
    let seconds = 1u64.checked_shl(failures.min(16)).unwrap_or(u64::MAX);
    Duration::from_secs(seconds).min(MAX_RETRY_DELAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: DeviceId = DeviceId::from_bytes([1; 32]);
    const LARGE: DeviceId = DeviceId::from_bytes([2; 32]);

    #[test]
    fn both_ends_keep_the_connection_dialed_by_the_smaller_id() {
        for (local, remote) in [(SMALL, LARGE), (LARGE, SMALL)] {
            assert_eq!(
                choose_connection(local, remote, SMALL, LARGE),
                Keep::Existing
            );
            assert_eq!(choose_connection(local, remote, LARGE, SMALL), Keep::New);
        }
    }

    #[test]
    fn a_redial_by_the_same_device_replaces_the_old_connection() {
        for dialer in [SMALL, LARGE] {
            assert_eq!(choose_connection(SMALL, LARGE, dialer, dialer), Keep::New);
        }
    }

    #[test]
    fn retries_back_off_exponentially_up_to_a_minute() {
        let seconds: Vec<_> = (0..8).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(seconds, [1, 2, 4, 8, 16, 32, 60, 60]);
        assert_eq!(retry_delay(u32::MAX), MAX_RETRY_DELAY);
    }
}
