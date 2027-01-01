//! An in-memory clipboard for tests.

use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use rclinc_core::{ClipText, ContentHash, Image, ImageData, Sensitivity};
use tokio::sync::watch;

use crate::{
    BackendStatus, ClipboardBackend, ClipboardChange, CopiedImage, Done, Health, OnChange,
    WriteError,
};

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
    image: watch::Sender<Option<Image>>,
    image_writes: Mutex<Vec<Image>>,
    on_change: Mutex<Option<OnChange>>,
    /// Reported when the backend catches up.
    unnoticed: Mutex<Option<ClipboardChange>>,
    problem: Mutex<Option<String>>,
    /// Whether the images that the daemon writes are not reported.
    knows_own_images: AtomicBool,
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

    /// The user copies a text, but the platform has not told the backend yet.
    pub fn copy_unnoticed(&self, text: &str, sensitivity: Sensitivity) {
        let text = ClipText::new(text);
        self.0.content.send_replace(Some(text.clone()));
        *lock(&self.0.unnoticed) = Some(ClipboardChange {
            text,
            image: None,
            sensitivity,
        });
    }

    /// The user copies an image. Files that are not valid are ignored, as on every platform.
    pub fn copy_image(&self, png: ImageData, sensitivity: Sensitivity) {
        if sensitivity == Sensitivity::Sensitive {
            return self.report(ClipboardChange {
                text: ClipText::new(""),
                image: None,
                sensitivity,
            });
        }
        let image = CopiedImage::from_png(png);
        if let Some(CopiedImage::Read { image, .. }) = &image {
            self.0.content.send_replace(None);
            self.0.image.send_replace(Some(image.clone()));
        }
        if image.is_some() {
            self.report(ClipboardChange {
                text: ClipText::new(""),
                image,
                sensitivity,
            });
        }
    }

    /// The present image.
    pub fn image(&self) -> Option<Image> {
        self.0.image.borrow().clone()
    }

    /// Every image the daemon wrote so far.
    pub fn image_writes(&self) -> Vec<Image> {
        lock(&self.0.image_writes).clone()
    }

    /// Forgets what the daemon wrote so far, for tests that measure memory. No real clipboard
    /// keeps more than the last image.
    pub fn forget_image_writes(&self) {
        lock(&self.0.image_writes).clear();
    }

    /// Waits until the clipboard contains this image.
    pub async fn wait_for_image(&self, hash: ContentHash) {
        let mut image = self.0.image.subscribe();
        let arrived =
            |image: &Option<Image>| image.as_ref().is_some_and(|image| image.hash() == hash);
        let _ = image.wait_for(arrived).await;
    }

    /// From now on the backend does not report the images it wrote itself, like those of real
    /// platforms.
    pub fn know_own_images(&self) {
        self.0.knows_own_images.store(true, Ordering::Relaxed);
    }

    /// From now on the backend says that it works only partially.
    pub fn degrade(&self, reason: &str) {
        *lock(&self.0.problem) = Some(reason.to_owned());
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
        self.0.image.send_replace(None);
        self.0.content.send_replace(Some(text.clone()));
        self.report(ClipboardChange {
            text,
            image: None,
            sensitivity,
        });
    }

    fn report(&self, change: ClipboardChange) {
        if let Some(on_change) = lock(&self.0.on_change).as_ref() {
            on_change(change);
        }
    }
}

impl ClipboardBackend for MockClipboard {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        lock(&self.0.writes).push(text.clone());
        self.set(text.clone(), Sensitivity::NotSensitive);
        Ok(())
    }

    fn handles_images(&self) -> bool {
        true
    }

    /// Unlike a real platform, this one reports it unless told otherwise.
    fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
        lock(&self.0.image_writes).push(image.clone());
        written();
        if self.0.knows_own_images.load(Ordering::Relaxed) {
            self.0.content.send_replace(None);
            self.0.image.send_replace(Some(image.clone()));
        } else {
            self.copy_image(image.data().clone(), Sensitivity::NotSensitive);
        }
        Ok(())
    }

    fn settle(&self, done: Done) {
        let unnoticed = lock(&self.0.unnoticed).take();
        unnoticed.into_iter().for_each(|change| self.report(change));
        done();
    }

    fn status(&self) -> BackendStatus {
        BackendStatus {
            name: "mock",
            health: match lock(&self.0.problem).clone() {
                None => Health::Good,
                Some(reason) => Health::Degraded(reason),
            },
            extension: None,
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
