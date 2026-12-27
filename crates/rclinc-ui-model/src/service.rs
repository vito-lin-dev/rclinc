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

/// What is known when there is no connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situation {
    /// Why there is none.
    pub loss: Loss,
    /// Whether the background service is set up to start at login, if that is known.
    pub installed: Option<bool>,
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
        Loss::Older => Plan::Tell(Trouble::ServiceOlder),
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
                was_connected,
                started,
                waited,
            };
            assert_eq!(decide(&situation), expected, "{situation:?}");
        }
    }
}
