//! Rules about connections that both ends have to apply identically.

use std::time::Duration;

use crate::DeviceId;

/// Longest pause between two connection attempts.
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);

/// How long one connection attempt may take.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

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
/// If both dialed at the same time, the connection dialed by the smaller device
/// id wins, so both ends keep the same one without talking about it.
///
/// Otherwise the new one wins, because a device only dials while it has no
/// connection. So the remote device has lost the existing one, for example in a
/// crash, even if it still looks alive from here. This is certain if it dialed
/// both, or if the existing one is older than any attempt can last.
pub fn choose_connection(
    local: DeviceId,
    remote: DeviceId,
    existing_dialer: DeviceId,
    existing_age: Duration,
    new_dialer: DeviceId,
) -> Keep {
    let simultaneous = existing_dialer != new_dialer && existing_age <= CONNECT_TIMEOUT;
    if simultaneous && existing_dialer == local.min(remote) {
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
                choose_connection(local, remote, SMALL, CONNECT_TIMEOUT, LARGE),
                Keep::Existing
            );
            assert_eq!(
                choose_connection(local, remote, LARGE, CONNECT_TIMEOUT, SMALL),
                Keep::New
            );
        }
    }

    #[test]
    fn a_redial_by_the_same_device_replaces_the_old_connection() {
        for dialer in [SMALL, LARGE] {
            assert_eq!(
                choose_connection(SMALL, LARGE, dialer, Duration::ZERO, dialer),
                Keep::New
            );
        }
    }

    #[test]
    fn a_dial_long_after_the_connection_means_that_it_was_lost() {
        let old = CONNECT_TIMEOUT + Duration::from_millis(1);
        for (local, remote) in [(SMALL, LARGE), (LARGE, SMALL)] {
            for (existing, new) in [(SMALL, LARGE), (LARGE, SMALL)] {
                assert_eq!(
                    choose_connection(local, remote, existing, old, new),
                    Keep::New
                );
            }
        }
    }

    #[test]
    fn retries_back_off_exponentially_up_to_a_minute() {
        let seconds: Vec<_> = (0..8).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(seconds, [1, 2, 4, 8, 16, 32, 60, 60]);
        assert_eq!(retry_delay(u32::MAX), MAX_RETRY_DELAY);
    }
}
