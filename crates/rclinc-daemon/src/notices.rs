//! Which events the user is told about, in which words, and how often.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use rclinc_clipboard::notify::Notice;
use rclinc_core::{DeviceId, Event, Membership};

use crate::terminal::harmless;

/// No more than this many notices within [`WINDOW`].
const LIMIT: usize = 5;

/// See [`LIMIT`].
const WINDOW: Duration = Duration::from_secs(60);

/// What to tell the user of the device `own` about an event, if anything.
///
/// Refused connections are left out on purpose: any stranger on the same network could
/// cause as many as it likes.
pub(crate) fn describe(event: &Event, own: DeviceId, members: &Membership) -> Option<Notice> {
    // The name is only a claim, so the beginning of the id is always there.
    let device = |id: &DeviceId| match members.joined(id) {
        Some(member) => format!("{} ({})", harmless(member.name.as_str()), id.short()),
        None => id.short(),
    };
    let notice = |title, body| Notice {
        title,
        body,
        urgent: false,
    };
    let urgent = |title, body| Notice {
        title,
        body,
        urgent: true,
    };
    Some(match event {
        // Whoever sits here has just joined, and is told below about being revoked.
        Event::DeviceJoined { device: id, .. } | Event::DeviceRevoked { device: id, .. }
            if *id == own =>
        {
            return None;
        }
        Event::DeviceJoined {
            device: id,
            introducer,
            introducer_revoked,
            ..
        } => {
            let (new, by) = (device(id), device(introducer));
            if *introducer_revoked {
                let body = format!(
                    "{new} was added by {by}, which has been revoked. If you do not know it, \
                     remove it with `rclinc revoke`."
                );
                urgent("Warning: a revoked device added another one", body)
            } else {
                notice(
                    "New device in your group",
                    format!("{new} was added by {by}."),
                )
            }
        }
        Event::DeviceRevoked { device: id, issuer } => {
            let body = format!("{} was removed by {}.", device(id), device(issuer));
            notice("Device removed from your group", body)
        }
        Event::LocalDeviceRevoked => {
            let body =
                "Another member removed it from the group. Nothing is synchronised any more.";
            urgent("This device has been removed", body.to_owned())
        }
        Event::PairingFailed { device: id, error } => {
            let body = format!("With {}: {error}. The code is no longer valid.", device(id));
            notice("Pairing failed", body)
        }
        _ => return None,
    })
}

/// Lets only so many notices through and sums up the rest.
#[derive(Debug, Default)]
pub(crate) struct Limiter {
    /// When the last ones were let through, oldest first.
    sent: VecDeque<Instant>,
    held_back: usize,
}

impl Limiter {
    /// Returns the notice if it may be shown now. Otherwise it only counts.
    pub(crate) fn offer(&mut self, notice: Notice, now: Instant) -> Option<Notice> {
        // What is held back already comes first.
        if self.held_back > 0 || self.free_at().is_some_and(|time| now < time) {
            self.held_back += 1;
            return None;
        }
        self.count(now);
        Some(notice)
    }

    /// When [`Self::summary`] will have something.
    pub(crate) fn summary_at(&self) -> Option<Instant> {
        self.free_at().filter(|_| self.held_back > 0)
    }

    /// One notice for all that were held back, once there is room for it.
    pub(crate) fn summary(&mut self, now: Instant) -> Option<Notice> {
        self.summary_at().filter(|time| *time <= now)?;
        self.count(now);
        let (count, plural) = match std::mem::take(&mut self.held_back) {
            1 => (1, ""),
            count => (count, "s"),
        };
        Some(Notice {
            title: "More has happened",
            body: format!("{count} other event{plural}. `rclinc events` shows them."),
            urgent: false,
        })
    }

    /// When the next notice may be shown, if there is anything to wait for.
    fn free_at(&self) -> Option<Instant> {
        let full = self.sent.len() == LIMIT;
        self.sent
            .front()
            .filter(|_| full)
            .map(|time| *time + WINDOW)
    }

    fn count(&mut self, now: Instant) {
        if self.sent.len() == LIMIT {
            self.sent.pop_front();
        }
        self.sent.push_back(now);
    }
}

#[cfg(test)]
mod tests {
    use rclinc_core::{Command, DeviceKey, DeviceName, Engine, PairingError, PersistentState};

    use super::*;

    fn id(byte: u8) -> DeviceId {
        DeviceId::from_bytes([byte; 32])
    }

    fn name(name: &str) -> DeviceName {
        DeviceName::new(name).unwrap()
    }

    /// A group of the device "here" and one called `name`.
    fn group(other: &str) -> Engine {
        let own = name("here");
        let mut engine =
            Engine::new(DeviceKey::from_bytes(&[1; 32]), PersistentState::new(own)).unwrap();
        engine.execute(Command::Init { name: None }).unwrap();
        let name = name(other);
        let device = id(2).into();
        engine.execute(Command::AddMember { device, name }).unwrap();
        engine
    }

    fn tell(engine: &Engine, event: &Event) -> Option<Notice> {
        describe(event, engine.id(), engine.membership())
    }

    fn joined(engine: &Engine, introducer_revoked: bool) -> Event {
        Event::DeviceJoined {
            device: id(2),
            name: engine.membership().joined(&id(2)).unwrap().name.clone(),
            introducer: engine.id(),
            introducer_revoked,
        }
    }

    #[test]
    fn every_kind_of_event_has_its_own_words() {
        let engine = group("laptop");
        let (own, laptop) = (engine.id(), id(2));
        let here = format!("here ({})", own.short());
        let laptop_shown = format!("laptop ({})", laptop.short());

        let notice = tell(&engine, &joined(&engine, false)).unwrap();
        assert_eq!(notice.title, "New device in your group");
        assert_eq!(notice.body, format!("{laptop_shown} was added by {here}."));
        assert!(!notice.urgent);

        let notice = tell(&engine, &joined(&engine, true)).unwrap();
        assert!(notice.title.starts_with("Warning") && notice.urgent);
        assert!(notice.body.contains("which has been revoked"));

        let (device, issuer) = (laptop, own);
        let notice = tell(&engine, &Event::DeviceRevoked { device, issuer }).unwrap();
        assert_eq!(notice.title, "Device removed from your group");
        assert_eq!(
            notice.body,
            format!("{laptop_shown} was removed by {here}.")
        );

        let notice = tell(&engine, &Event::LocalDeviceRevoked).unwrap();
        assert!(notice.title.contains("This device") && notice.urgent);

        let (device, error) = (id(3), PairingError::WrongCode);
        let notice = tell(&engine, &Event::PairingFailed { device, error }).unwrap();
        assert_eq!(notice.title, "Pairing failed");
        assert!(notice.body.contains(&id(3).short()), "{}", notice.body);
        assert!(notice.body.contains("the code was wrong"));
    }

    #[test]
    fn strangers_and_the_own_joining_cause_no_notice() {
        let engine = group("laptop");
        let (own, stranger) = (engine.id(), id(3));
        for event in [
            Event::NonMemberRejected { device: stranger },
            Event::ClockExhausted,
            Event::DeviceRevoked {
                device: own,
                issuer: id(2),
            },
            Event::DeviceJoined {
                device: own,
                name: name("here"),
                introducer: id(2),
                introducer_revoked: false,
            },
        ] {
            assert_eq!(tell(&engine, &event), None, "{event}");
        }
    }

    #[test]
    fn invariant_s19_a_name_stays_in_the_details() {
        let name = "\"; do shell script \"id\" \\ $(id) \u{202e}";
        let engine = group(name);
        let notice = tell(&engine, &joined(&engine, false)).unwrap();
        assert_eq!(notice.title, "New device in your group");
        let shown = name.replace('\u{202e}', "\u{fffd}");
        assert!(notice.body.starts_with(&shown), "{}", notice.body);
    }

    #[test]
    fn no_more_than_five_notices_a_minute() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let notice = |number: u64| Notice {
            title: "",
            body: number.to_string(),
            urgent: false,
        };
        let mut limiter = Limiter::default();
        for second in 0..5 {
            assert!(limiter.offer(notice(second), at(second)).is_some());
            assert_eq!(limiter.summary_at(), None);
        }
        for second in 5..8 {
            assert_eq!(limiter.offer(notice(second), at(second)), None);
        }
        // The first one was at 0, so there is room again at 60.
        assert_eq!(limiter.summary_at(), Some(at(60)));
        assert_eq!(limiter.summary(at(59)), None);
        // Even now, the summary goes first.
        assert_eq!(limiter.offer(notice(8), at(60)), None);
        let summary = limiter.summary(at(60)).unwrap();
        assert!(summary.body.starts_with("4 other events."), "{summary:?}");
        assert_eq!(limiter.summary(at(60)), None);
        // The second one was at 1.
        assert_eq!(limiter.offer(notice(9), at(60)), None);
        let summary = limiter.summary(at(61)).unwrap();
        assert!(summary.body.starts_with("1 other event."), "{summary:?}");
        assert!(limiter.offer(notice(10), at(200)).is_some());
    }

    #[test]
    fn no_minute_ever_has_more_than_five() {
        let start = Instant::now();
        let mut limiter = Limiter::default();
        let mut shown = Vec::new();
        for second in 0..1_000 {
            let now = start + Duration::from_secs(second);
            let notice = Notice {
                title: "",
                body: String::new(),
                urgent: false,
            };
            // Two events in some seconds, none in others.
            for _ in 0..(second * second) % 3 {
                shown.extend(limiter.offer(notice.clone(), now).map(|_| second));
            }
            shown.extend(limiter.summary(now).map(|_| second));
        }
        assert!(
            shown.windows(6).all(|six| six[5] - six[0] >= 60),
            "{shown:?}"
        );
        assert!(shown.len() > 70, "{shown:?}");
    }
}
