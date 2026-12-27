//! What to do about the background service. Only decisions; somebody else carries them out.

use std::time::Duration;

use crate::text::Trouble;

/// Why there is no connection to the background service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loss {
    /// Nobody answers.
    NotRunning,
    /// It speaks an older version of the control channel.
    Older,
    /// It speaks a newer one.
    Newer,
    /// Something else, for the technical details.
    Other(String),
}

/// Which copy of rclinc the background service is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// That of this app.
    Own,
    /// One that was installed separately and starts at login.
    Other,
    /// It was started in another way, for example in a terminal.
    Unknown,
}

/// What is known when there is no connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situation {
    /// Why there is none.
    pub loss: Loss,
    /// Whether the background service is set up to start at login, if that is known.
    pub installed: Option<bool>,
    /// Which copy probably runs, if one does.
    pub origin: Origin,
    /// Whether that of this app will still be there after the next login.
    pub lasting: bool,
    /// Whether there has been a connection since the interface or the user started it last.
    pub was_connected: bool,
    /// Whether the interface has started it already.
    pub started: bool,
    /// How long there has been no connection, or since it was started.
    pub waited: Duration,
}

/// What to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Start the one that is set up to start at login.
    StartService,
    /// Start one that ends together with the interface.
    StartOwn,
    /// Try to connect again in a moment.
    Wait,
    /// Tell the user and leave it to them, but go on trying to connect.
    Tell(Trouble),
}

/// How long the background service may take to start, or to come back by itself.
pub(crate) const PATIENCE: Duration = Duration::from_secs(20);

/// Decides what to do.
pub fn decide(situation: &Situation) -> Plan {
    let is_early = situation.waited < PATIENCE;
    match situation.loss {
        Loss::Older => Plan::Tell(match situation.origin {
            Origin::Own => Trouble::ServiceOlder,
            Origin::Other if situation.lasting => Trouble::ServiceOlderCopy,
            Origin::Other => Trouble::ServiceOlderPlace,
            Origin::Unknown => Trouble::ServiceOlderManual,
        }),
        Loss::Newer => Plan::Tell(Trouble::ServiceNewer),
        // It ends or restarts, or the system starts it again after a crash.
        _ if situation.was_connected && is_early => Plan::Wait,
        // Somebody has ended it, so it is not for us to start it again.
        _ if situation.was_connected => Plan::Tell(Trouble::ServiceStopped),
        _ if situation.started && is_early => Plan::Wait,
        _ if situation.started => Plan::Tell(Trouble::ServiceFailed),
        // Somebody is there, so a second one could not start.
        Loss::Other(_) if is_early => Plan::Wait,
        Loss::Other(_) => Plan::Tell(Trouble::ServiceFailed),
        Loss::NotRunning if situation.installed == Some(true) => Plan::StartService,
        Loss::NotRunning => Plan::StartOwn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_situation_has_its_plan() {
        let other = || Loss::Other("no".to_owned());
        let (early, late) = (Duration::from_secs(1), PATIENCE);
        for (loss, installed, was_connected, started, waited, expected) in [
            // At the start.
            (
                Loss::NotRunning,
                Some(true),
                false,
                false,
                early,
                Plan::StartService,
            ),
            (
                Loss::NotRunning,
                Some(false),
                false,
                false,
                early,
                Plan::StartOwn,
            ),
            (Loss::NotRunning, None, false, false, early, Plan::StartOwn),
            (other(), Some(true), false, false, early, Plan::Wait),
            (
                other(),
                None,
                false,
                false,
                late,
                Plan::Tell(Trouble::ServiceFailed),
            ),
            // It has been started.
            (Loss::NotRunning, Some(true), false, true, early, Plan::Wait),
            (
                Loss::NotRunning,
                None,
                false,
                true,
                late,
                Plan::Tell(Trouble::ServiceFailed),
            ),
            // It was there and is gone.
            (Loss::NotRunning, Some(true), true, false, early, Plan::Wait),
            (
                Loss::NotRunning,
                Some(true),
                true,
                true,
                late,
                Plan::Tell(Trouble::ServiceStopped),
            ),
            (
                other(),
                None,
                true,
                false,
                late,
                Plan::Tell(Trouble::ServiceStopped),
            ),
            // Another version, no matter what.
            (
                Loss::Older,
                Some(true),
                true,
                true,
                early,
                Plan::Tell(Trouble::ServiceOlder),
            ),
            (
                Loss::Newer,
                None,
                false,
                false,
                late,
                Plan::Tell(Trouble::ServiceNewer),
            ),
        ] {
            let situation = Situation {
                loss,
                installed,
                origin: Origin::Own,
                lasting: true,
                was_connected,
                started,
                waited,
            };
            assert_eq!(decide(&situation), expected, "{situation:?}");
        }
    }

    /// Restarting only helps if the same copy has been updated.
    #[test]
    fn the_way_out_of_an_old_version_depends_on_where_it_comes_from() {
        for (origin, lasting, expected) in [
            (Origin::Own, true, Trouble::ServiceOlder),
            (Origin::Own, false, Trouble::ServiceOlder),
            (Origin::Other, true, Trouble::ServiceOlderCopy),
            (Origin::Other, false, Trouble::ServiceOlderPlace),
            (Origin::Unknown, true, Trouble::ServiceOlderManual),
            (Origin::Unknown, false, Trouble::ServiceOlderManual),
        ] {
            for (was_connected, started) in [(false, false), (true, false), (false, true)] {
                let situation = Situation {
                    loss: Loss::Older,
                    installed: None,
                    origin,
                    lasting,
                    was_connected,
                    started,
                    waited: Duration::ZERO,
                };
                assert_eq!(decide(&situation), Plan::Tell(expected), "{situation:?}");
            }
        }
    }
}
