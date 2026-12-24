//! Wayland compositors with a data-control protocol, such as KDE Plasma,
//! Sway and Hyprland.
//!
//! The compositor announces every new selection together with its formats, so
//! nothing has to be polled.

use std::{
    io::Read,
    sync::{Arc, Mutex, PoisonError, mpsc::channel},
    thread,
};

use arboard::Clipboard;
use rclinc_core::{ClipText, MAX_TEXT_BYTES, Sensitivity};
use wl_clipboard_rs::{
    paste::Seat,
    watch::{CancelHandle, ClipboardEvent, ClipboardType, Offer, Watcher},
};

use super::SENSITIVE_MIME;
use crate::{BackendStatus, ClipboardBackend, ClipboardChange, Health, OnChange, WriteError};

/// Text formats in order of preference.
const TEXT_MIMES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
    "TEXT",
];

struct DataControl {
    /// Must stay alive: it answers paste requests for the text we wrote.
    clipboard: Mutex<Clipboard>,
    health: Arc<Mutex<Health>>,
    watcher: CancelHandle,
}

pub(crate) fn open(on_change: OnChange) -> Result<Box<dyn ClipboardBackend>, String> {
    let health = Arc::new(Mutex::new(Health::Good));
    let shared_health = health.clone();
    let (opened, result) = channel();
    let run = move || {
        // Fails if the compositor lacks the protocol. arboard would silently
        // use X11 instead.
        let mut watcher = match Watcher::new(ClipboardType::Regular, Seat::Unspecified) {
            Ok(watcher) => watcher,
            Err(error) => {
                let _ = opened.send(Err(error.to_string()));
                return;
            }
        };
        let _ = opened.send(Ok(watcher.cancel_handle()));
        if let Err(problem) = watch(&mut watcher, &on_change) {
            let problem = format!("lost the Wayland compositor: {problem}");
            *shared_health.lock().unwrap_or_else(PoisonError::into_inner) =
                Health::Degraded(problem);
        }
    };
    thread::Builder::new()
        .name("clipboard-data-control".to_owned())
        .spawn(run)
        .map_err(|error| format!("data-control: {error}"))?;
    let watcher = result
        .recv()
        .unwrap_or_else(|_| Err("the clipboard thread crashed".to_owned()))
        .map_err(|problem| format!("data-control: {problem}"))?;
    let clipboard = Clipboard::new().map_err(|error| format!("data-control: {error}"))?;
    Ok(Box::new(DataControl {
        clipboard: Mutex::new(clipboard),
        health,
        watcher,
    }))
}

/// Reports changes until cancelled.
fn watch(watcher: &mut Watcher, on_change: &OnChange) -> Result<(), String> {
    // The first event describes the content present at the start.
    let mut is_baseline = true;
    while let Some(event) = watcher.next_event().map_err(|error| error.to_string())? {
        if std::mem::take(&mut is_baseline) {
            continue;
        }
        if let ClipboardEvent::Changed {
            mime_types,
            mut offer,
            ..
        } = event
            && let Some(change) = read(&mime_types, &mut offer)
        {
            on_change(change);
        }
    }
    Ok(())
}

fn read(mime_types: &[String], offer: &mut Offer<'_>) -> Option<ClipboardChange> {
    let offers = |mime: &&str| mime_types.iter().any(|offered| offered == mime);
    if offers(&SENSITIVE_MIME) {
        return Some(ClipboardChange {
            text: ClipText::new(""),
            sensitivity: Sensitivity::Sensitive,
        });
    }
    let mime = TEXT_MIMES.into_iter().find(offers)?;
    let mut bytes = Vec::new();
    // One byte more than allowed is enough for the engine to refuse the text.
    let limit = u64::try_from(MAX_TEXT_BYTES).ok()? + 1;
    let pipe = offer.receive(mime).ok()?;
    pipe.take(limit).read_to_end(&mut bytes).ok()?;
    // A cut in the middle of a character must not turn "too large" into "not
    // text", hence the lossy conversion, which never shortens the text.
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(ClipboardChange {
        text: ClipText::new(text),
        sensitivity: Sensitivity::NotSensitive,
    })
}

impl ClipboardBackend for DataControl {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        let mut clipboard = self
            .clipboard
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        clipboard
            .set_text(text.as_str())
            .map_err(|error| WriteError(error.to_string()))
    }

    fn status(&self) -> BackendStatus {
        let health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        BackendStatus {
            name: "data-control",
            health: health.clone(),
        }
    }
}

impl Drop for DataControl {
    fn drop(&mut self) {
        self.watcher.cancel();
    }
}
