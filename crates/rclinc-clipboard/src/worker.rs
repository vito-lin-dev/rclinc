//! Runs a clipboard that has to be checked regularly on its own thread.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{RecvTimeoutError, SendError, Sender, channel},
    },
    thread,
    time::Duration,
};

use rclinc_core::{ClipText, Image};

use crate::{BackendStatus, ClipboardBackend, ClipboardChange, Done, Health, OnChange, WriteError};

/// Pause between two checks.
pub(crate) const CHECK_INTERVAL: Duration = Duration::from_millis(500);

/// A clipboard with a cheap way to tell whether it changed. Lives on the
/// worker thread for as long as the backend exists.
pub(crate) trait Platform {
    /// Whether the content may have changed since the last call.
    fn changed(&mut self) -> bool;

    /// Reads the content after a change. `None` means there is nothing to
    /// report, for instance because it is not text.
    fn read(&mut self) -> Option<ClipboardChange>;

    /// Replaces the content.
    fn write(&mut self, text: &ClipText) -> Result<(), String>;

    /// Whether [`Platform::write_image`] works and images are reported.
    fn handles_images(&self) -> bool {
        false
    }

    /// Replaces the content by an image.
    fn write_image(&mut self, _image: &Image) -> Result<(), String> {
        Err("it does not take images".to_owned())
    }

    /// Current health.
    fn health(&self) -> Health;
}

/// What the thread is asked to do between its checks.
enum Job {
    Write(ClipText),
    WriteImage(Image, Done),
    /// Check right now, then call this.
    Settle(Done),
}

struct WorkerBackend {
    name: &'static str,
    jobs: Sender<Job>,
    health: Arc<Mutex<Health>>,
    handles_images: bool,
}

/// Opens a platform on a new thread and starts watching it. Whatever is in the
/// clipboard at that time is not reported.
pub(crate) fn start<P: Platform>(
    name: &'static str,
    interval: Duration,
    open: impl FnOnce() -> Result<P, String> + Send + 'static,
    on_change: OnChange,
) -> Result<Box<dyn ClipboardBackend>, String> {
    let (jobs, incoming) = channel();
    let (opened, result) = channel();
    let health = Arc::new(Mutex::new(Health::Good));
    let shared_health = health.clone();
    let run = move || {
        let mut platform = match open() {
            Ok(platform) => platform,
            Err(problem) => {
                let _ = opened.send(Err(problem));
                return;
            }
        };
        let publish = |platform: &P, write_problem: &Option<String>| {
            let health = match write_problem {
                None => platform.health(),
                Some(problem) => Health::Degraded(format!("writing failed: {problem}")),
            };
            *shared_health.lock().unwrap_or_else(PoisonError::into_inner) = health;
        };
        // Take note of the present content without reporting it.
        platform.changed();
        let mut write_problem = None;
        publish(&platform, &write_problem);
        let _ = opened.send(Ok(platform.handles_images()));
        loop {
            let mut done = None;
            match incoming.recv_timeout(interval) {
                Ok(Job::Write(text)) => write_problem = platform.write(&text).err(),
                Ok(Job::WriteImage(image, written)) => {
                    write_problem = platform.write_image(&image).err();
                    // Whatever is read from now on was read after that.
                    if write_problem.is_none() {
                        written();
                    }
                }
                Ok(Job::Settle(call)) => done = Some(call),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let change = if platform.changed() {
                platform.read()
            } else {
                None
            };
            // Before the report, so that whoever receives it sees the health
            // that goes with it.
            publish(&platform, &write_problem);
            if let Some(change) = change {
                on_change(change);
            }
            if let Some(done) = done {
                // Reading gives up if the clipboard changes meanwhile, and leaves the
                // rest to the next check. That would be too late here.
                platform.changed();
                done();
            }
        }
    };
    thread::Builder::new()
        .name(format!("clipboard-{name}"))
        .spawn(run)
        .map_err(|error| format!("cannot start the {name} thread: {error}"))?;
    let handles_images = result
        .recv()
        .unwrap_or_else(|_| Err("the clipboard thread crashed".to_owned()))
        .map_err(|problem| format!("{name}: {problem}"))?;
    Ok(Box::new(WorkerBackend {
        name,
        jobs,
        health,
        handles_images,
    }))
}

impl ClipboardBackend for WorkerBackend {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        self.jobs
            .send(Job::Write(text.clone()))
            .map_err(|_| WriteError("the clipboard thread has ended".to_owned()))
    }

    fn handles_images(&self) -> bool {
        self.handles_images
    }

    fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
        self.jobs
            .send(Job::WriteImage(image.clone(), written))
            .map_err(|_| WriteError("the clipboard thread has ended".to_owned()))
    }

    fn settle(&self, done: Done) {
        // Without the thread there will be no more reports.
        if let Err(SendError(Job::Settle(done))) = self.jobs.send(Job::Settle(done)) {
            done();
        }
    }

    fn status(&self) -> BackendStatus {
        let health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        BackendStatus {
            name: self.name,
            health: health.clone(),
            extension: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;

    use rclinc_core::Sensitivity;

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(10);

    /// Content and change count shared with the test.
    type Content = Arc<Mutex<(u32, String)>>;

    struct Fake {
        content: Content,
        seen: u32,
    }

    impl Platform for Fake {
        fn changed(&mut self) -> bool {
            let count = self.content.lock().unwrap().0;
            std::mem::replace(&mut self.seen, count) != count
        }

        fn read(&mut self) -> Option<ClipboardChange> {
            let mut content = self.content.lock().unwrap();
            if content.1 == "replaced while reading" {
                content.0 += 1;
                content.1 = "private".to_owned();
                return None;
            }
            let text = content.1.clone();
            (text != "not text").then(|| ClipboardChange {
                text: ClipText::new(text),
                image: None,
                sensitivity: Sensitivity::NotSensitive,
            })
        }

        fn write(&mut self, text: &ClipText) -> Result<(), String> {
            if text.as_str() == "fail" {
                return Err("no".to_owned());
            }
            set(&self.content, text.as_str());
            Ok(())
        }

        fn health(&self) -> Health {
            Health::Good
        }
    }

    fn set(content: &Content, text: &str) {
        let mut content = content.lock().unwrap();
        content.0 += 1;
        content.1 = text.to_owned();
    }

    fn start_fake(content: &Content) -> (Box<dyn ClipboardBackend>, Receiver<String>) {
        start_slow_fake(content, Duration::from_millis(1))
    }

    fn start_slow_fake(
        content: &Content,
        interval: Duration,
    ) -> (Box<dyn ClipboardBackend>, Receiver<String>) {
        let (sender, reports) = channel();
        let content = content.clone();
        let backend = start(
            "fake",
            interval,
            move || Ok(Fake { content, seen: 0 }),
            Arc::new(move |change: ClipboardChange| {
                let _ = sender.send(change.text.as_str().to_owned());
            }),
        );
        (backend.unwrap(), reports)
    }

    #[test]
    fn changes_are_reported_but_the_initial_content_is_not() {
        let content = Content::default();
        set(&content, "before the start");
        let (backend, reports) = start_fake(&content);
        set(&content, "copied");
        assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), "copied");
        set(&content, "not text");
        backend.write(&ClipText::new("written")).unwrap();
        assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), "written");
        assert_eq!(content.lock().unwrap().1, "written");
        // The thread ends with the backend.
        drop(backend);
        assert!(reports.recv_timeout(PATIENCE).is_err());
    }

    #[test]
    fn settling_reports_first_and_does_not_wait_for_the_next_check() {
        let content = Content::default();
        let (backend, reports) = start_slow_fake(&content, Duration::from_secs(3600));
        let (sender, done) = channel();
        set(&content, "just copied");
        for _ in 0..2 {
            let sender = sender.clone();
            backend.settle(Box::new(move || sender.send(()).unwrap()));
            done.recv_timeout(PATIENCE).unwrap();
        }
        assert_eq!(reports.try_iter().collect::<Vec<_>>(), ["just copied"]);
    }

    #[test]
    fn invariant_s17_a_change_during_the_last_check_is_not_reported_later() {
        let content = Content::default();
        let (backend, reports) = start_slow_fake(&content, Duration::from_secs(3600));
        // Reading it finds that the clipboard has changed once more.
        set(&content, "replaced while reading");
        // The second time stands for the next regular check.
        for _ in 0..2 {
            let (sender, done) = channel();
            backend.settle(Box::new(move || sender.send(()).unwrap()));
            done.recv_timeout(PATIENCE).unwrap();
        }
        assert_eq!(content.lock().unwrap().1, "private");
        assert_eq!(reports.try_iter().count(), 0);
    }

    #[test]
    fn a_failed_write_shows_in_the_status_until_one_succeeds() {
        let content = Content::default();
        let (backend, reports) = start_fake(&content);
        backend.write(&ClipText::new("fail")).unwrap();
        backend.write(&ClipText::new("works")).unwrap();
        assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), "works");
        let failing = Health::Degraded("writing failed: no".to_owned());
        backend.write(&ClipText::new("fail")).unwrap();
        set(&content, "marker");
        assert_eq!(reports.recv_timeout(PATIENCE).unwrap(), "marker");
        assert_eq!(backend.status().health, failing);
    }

    #[test]
    fn a_platform_that_does_not_open_is_an_error() {
        let open = || Err::<Fake, _>("no display".to_owned());
        let result = start("fake", CHECK_INTERVAL, open, Arc::new(|_| {}));
        assert_eq!(result.err().unwrap(), "fake: no display");
    }
}
