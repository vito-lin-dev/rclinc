//! Notifications on the desktop.
//!
//! Names in a notice were chosen by other devices. They are only ever handed over as
//! data, never as a part of a command or script.

#[cfg(any(target_os = "linux", all(unix, test)))]
mod desktop;
#[cfg(any(target_os = "macos", test))]
mod macos;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
#[cfg(any(target_os = "linux", target_os = "macos", test))]
use std::{sync::mpsc, thread};

/// Something the user should know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// What kind of thing happened. Never contains anything from other devices.
    pub title: &'static str,
    /// The details.
    pub body: String,
    /// Whether it should stay until the user has seen it, where that is possible.
    pub urgent: bool,
}

/// Whether notices reach the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyStatus {
    /// As far as we know.
    On,
    /// The user does not want any.
    Off,
    /// Not on this system.
    Unsupported,
    /// The last one could not be delivered, for the given reason.
    Degraded(String),
}

/// Delivers notices.
pub trait Notifier: Send {
    /// Delivers a notice. Returns at once; failures only show in the status.
    fn send(&self, notice: Notice);

    /// Whether that works.
    fn status(&self) -> NotifyStatus;
}

/// Delivers nothing, for the given reason.
struct Idle(NotifyStatus);

impl Notifier for Idle {
    fn send(&self, _notice: Notice) {}

    fn status(&self) -> NotifyStatus {
        self.0.clone()
    }
}

/// For users who do not want notifications.
pub fn disabled() -> Box<dyn Notifier> {
    Box::new(Idle(NotifyStatus::Off))
}

/// The notifications of this system.
pub fn open() -> Box<dyn Notifier> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    return Box::new(Worker::new(send_now));
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    return Box::new(Idle(NotifyStatus::Unsupported));
}

/// Delivers a notice and waits until the system has accepted it.
pub fn send_now(notice: &Notice) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return desktop::send(notice);
    #[cfg(target_os = "macos")]
    return macos::send(notice);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = notice;
        Err("notifications are not supported on this system".to_owned())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Delivers in a thread of its own, because the desktop may take its time.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
struct Worker {
    notices: mpsc::Sender<Notice>,
    problem: Arc<Mutex<Option<String>>>,
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
impl Worker {
    fn new(deliver: impl Fn(&Notice) -> Result<(), String> + Send + 'static) -> Self {
        let (notices, waiting) = mpsc::channel();
        let problem = Arc::new(Mutex::new(None));
        let shared = Arc::clone(&problem);
        // Ends once the sender is gone.
        thread::spawn(move || {
            for notice in waiting {
                let result = deliver(&notice);
                if let Err(reason) = &result {
                    tracing::warn!("cannot show a notification: {reason}");
                }
                *lock(&shared) = result.err();
            }
        });
        Self { notices, problem }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
impl Notifier for Worker {
    fn send(&self, notice: Notice) {
        let _ = self.notices.send(notice);
    }

    fn status(&self) -> NotifyStatus {
        match &*lock(&self.problem) {
            None => NotifyStatus::On,
            Some(reason) => NotifyStatus::Degraded(reason.clone()),
        }
    }
}

/// Collects notices for tests. Clones share them.
#[derive(Debug, Clone, Default)]
pub struct MockNotifier(Arc<Mutex<Vec<Notice>>>);

impl MockNotifier {
    /// Everything sent so far.
    pub fn notices(&self) -> Vec<Notice> {
        lock(&self.0).clone()
    }
}

impl Notifier for MockNotifier {
    fn send(&self, notice: Notice) {
        lock(&self.0).push(notice);
    }

    fn status(&self) -> NotifyStatus {
        NotifyStatus::On
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc::channel, time::Duration};

    use super::*;

    /// A name that tries everything it could be mistaken for.
    pub(super) const ATTACK: &str =
        "a\"; \\\" & (do shell script \"id\") & '$(id)' `id`\n\x1b[31m <b>x</b> -e %s";

    pub(super) fn notice() -> Notice {
        Notice {
            title: "New device",
            body: format!("{ATTACK} was added."),
            urgent: false,
        }
    }

    #[test]
    fn a_failure_shows_in_the_status_until_it_works_again() {
        let (answers, next) = channel::<Result<(), String>>();
        let (delivered, done) = channel();
        let worker = Worker::new(move |_| {
            let answer = next.recv().unwrap();
            let _ = delivered.send(());
            answer
        });
        assert_eq!(worker.status(), NotifyStatus::On);
        let broken = NotifyStatus::Degraded("no desktop".to_owned());
        for (answer, expected) in [
            (Err("no desktop".to_owned()), broken),
            (Ok(()), NotifyStatus::On),
        ] {
            answers.send(answer).unwrap();
            worker.send(notice());
            done.recv_timeout(Duration::from_secs(10)).unwrap();
            // The status follows right after the delivery.
            let started = std::time::Instant::now();
            while worker.status() != expected {
                assert!(started.elapsed() < Duration::from_secs(10));
                thread::yield_now();
            }
        }
    }

    #[test]
    fn whoever_wants_none_gets_none() {
        let notifier = disabled();
        notifier.send(notice());
        assert_eq!(notifier.status(), NotifyStatus::Off);
    }
}
