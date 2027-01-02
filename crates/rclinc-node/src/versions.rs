//! Which members use a version of rclinc that does not go together with this one.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use rclinc_core::{DeviceId, VersionGap};

/// The user hears about the same device again after this time.
const REMINDER: Duration = Duration::from_secs(24 * 60 * 60);

/// What is known since the start of the daemon. A device stays here until it works again: when
/// it is switched off, its version is still the reason why nothing can be shared.
#[derive(Debug, Default)]
pub(crate) struct Versions {
    gaps: BTreeMap<DeviceId, VersionGap>,
    /// When the user was told about which device.
    told: BTreeMap<DeviceId, Instant>,
}

impl Versions {
    /// Remembers that `device` does not fit. Returns whether that is new, because every
    /// attempt to connect finds it out again.
    pub(crate) fn differ(&mut self, device: DeviceId, gap: VersionGap) -> bool {
        self.gaps.insert(device, gap) != Some(gap)
    }

    /// Remembers that `device` works together with this one.
    pub(crate) fn fit(&mut self, device: DeviceId) {
        self.gaps.remove(&device);
    }

    /// What is wrong with the version of `device`, if anything.
    pub(crate) fn gap(&self, device: DeviceId) -> Option<VersionGap> {
        self.gaps.get(&device).copied()
    }

    /// Whether to tell the user about `device` now. If so, that counts as done.
    pub(crate) fn tell(&mut self, device: DeviceId, now: Instant) -> bool {
        let recently = |time: &Instant| now.duration_since(*time) < REMINDER;
        if self.told.get(&device).is_some_and(recently) {
            return false;
        }
        self.told.insert(device, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICE: DeviceId = DeviceId::from_bytes([1; 32]);
    const OTHER: DeviceId = DeviceId::from_bytes([2; 32]);

    #[test]
    fn a_device_is_news_until_it_fits_again() {
        let mut versions = Versions::default();
        assert_eq!(versions.gap(DEVICE), None);
        assert!(versions.differ(DEVICE, VersionGap::Other));
        assert!(!versions.differ(DEVICE, VersionGap::Other));
        assert!(versions.differ(DEVICE, VersionGap::Newer));
        assert_eq!(versions.gap(DEVICE), Some(VersionGap::Newer));
        assert_eq!(versions.gap(OTHER), None);
        versions.fit(DEVICE);
        assert_eq!(versions.gap(DEVICE), None);
        assert!(versions.differ(DEVICE, VersionGap::Newer));
    }

    #[test]
    fn the_user_hears_once_a_day_about_each_device() {
        let start = Instant::now();
        let hours = |hours: u64| start + Duration::from_secs(hours * 60 * 60);
        let mut versions = Versions::default();
        assert!(versions.tell(DEVICE, start));
        assert!(versions.tell(OTHER, hours(1)));
        // Also if it had worked in between.
        versions.fit(DEVICE);
        assert!(!versions.tell(DEVICE, hours(23)));
        assert!(versions.tell(DEVICE, hours(24)));
        assert!(!versions.tell(DEVICE, hours(47)));
    }
}
