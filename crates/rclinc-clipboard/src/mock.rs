//! An in-memory clipboard for tests.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rclinc_core::{ClipText, Sensitivity};
use tokio::sync::watch;

use crate::{BackendStatus, ClipboardBackend, ClipboardChange, Health, OnChange, WriteError};

/// A simulated clipboard. Clones share the same content.
///
/// Like a real platform it reports a change after every write, including
/// those made by the daemon itself.
#[derive(Clone, Default)]
pub struct MockClipboard(Arc<Shared>);

#[derive(Default)]
struct Shared {
    content: watch::Sender<Option<ClipText>>,
    writes: Mutex<Vec<ClipText>>,
    on_change: Mutex<Option<OnChange>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MockClipboard {
    /// An empty clipboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the backend a daemon uses. Connecting again, as a restarted
    /// daemon does, replaces the receiver of change reports.
    pub fn backend(&self, on_change: OnChange) -> Box<dyn ClipboardBackend> {
        *lock(&self.0.on_change) = Some(on_change);
        Box::new(self.clone())
    }

    /// The user copies a text.
    pub fn copy(&self, text: &str, sensitivity: Sensitivity) {
        self.set(ClipText::new(text), sensitivity);
    }

    /// The present content.
    pub fn content(&self) -> Option<ClipText> {
        self.0.content.borrow().clone()
    }

    /// Everything the daemon wrote so far.
    pub fn writes(&self) -> Vec<ClipText> {
        lock(&self.0.writes).clone()
    }

    /// Waits until the clipboard contains `text`.
    pub async fn wait_for(&self, text: &str) {
        let mut content = self.0.content.subscribe();
        let arrived = |content: &Option<ClipText>| {
            content
                .as_ref()
                .is_some_and(|content| content.as_str() == text)
        };
        let _ = content.wait_for(arrived).await;
    }

    fn set(&self, text: ClipText, sensitivity: Sensitivity) {
        self.0.content.send_replace(Some(text.clone()));
        if let Some(on_change) = lock(&self.0.on_change).as_ref() {
            on_change(ClipboardChange { text, sensitivity });
        }
    }
}

impl ClipboardBackend for MockClipboard {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        lock(&self.0.writes).push(text.clone());
        self.set(text.clone(), Sensitivity::NotSensitive);
        Ok(())
    }

    fn status(&self) -> BackendStatus {
        BackendStatus {
            name: "mock",
            health: Health::Good,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_and_writes_are_both_reported() {
        let clipboard = MockClipboard::new();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let sink = reports.clone();
        let backend = clipboard.backend(Arc::new(move |change| lock(&sink).push(change)));
        clipboard.copy("copied", Sensitivity::Sensitive);
        backend.write(&ClipText::new("written")).unwrap();

        let reports: Vec<_> = lock(&reports)
            .iter()
            .map(|change| (change.text.as_str().to_owned(), change.sensitivity))
            .collect();
        assert_eq!(
            reports,
            [
                ("copied".to_owned(), Sensitivity::Sensitive),
                ("written".to_owned(), Sensitivity::NotSensitive)
            ]
        );
        assert_eq!(clipboard.writes(), [ClipText::new("written")]);
        assert_eq!(clipboard.content(), Some(ClipText::new("written")));
    }
}
