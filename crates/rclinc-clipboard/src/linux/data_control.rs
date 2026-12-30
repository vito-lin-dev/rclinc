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
use crate::{
    BackendStatus, ClipboardBackend, ClipboardChange, Done, Health, OnChange, WriteError,
    reports::Reports,
};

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
    reports: Arc<Reports>,
    watcher: CancelHandle,
}

pub(crate) fn open(on_change: OnChange) -> Result<Box<dyn ClipboardBackend>, String> {
    let health = Arc::new(Mutex::new(Health::Good));
    let shared_health = health.clone();
    let reports = Arc::new(Reports::new(on_change));
    let shared_reports = reports.clone();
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
        if let Err(problem) = watch(&mut watcher, &shared_reports) {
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
        reports,
        watcher,
    }))
}

/// Reports changes until cancelled.
fn watch(watcher: &mut Watcher, reports: &Arc<Reports>) -> Result<(), String> {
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
        {
            report(&mime_types, &mut offer, reports);
        }
    }
    Ok(())
}

fn report(mime_types: &[String], offer: &mut Offer<'_>, reports: &Arc<Reports>) {
    let ticket = reports.begin();
    let offers = |mime: &&str| mime_types.iter().any(|offered| offered == mime);
    if offers(&SENSITIVE_MIME) {
        let change = ClipboardChange {
            text: ClipText::new(""),
            image: None,
            sensitivity: Sensitivity::Sensitive,
        };
        reports.finish(ticket, change);
        return;
    }
    let Some(mime) = TEXT_MIMES.into_iter().find(offers) else {
        return;
    };
    let Ok(pipe) = offer.receive(mime) else {
        return;
    };
    // The other program decides how long this takes. Meanwhile we have to hear about
    // newer changes, hence a thread of its own.
    let reports = reports.clone();
    let read = move || {
        if let Some(text) = read(pipe) {
            let sensitivity = Sensitivity::NotSensitive;
            reports.finish(
                ticket,
                ClipboardChange {
                    text,
                    image: None,
                    sensitivity,
                },
            );
        }
    };
    // Without a thread this change is lost, like any other that cannot be read.
    let _ = thread::Builder::new()
        .name("clipboard-read".to_owned())
        .spawn(read);
}

fn read(pipe: impl Read) -> Option<ClipText> {
    let mut bytes = Vec::new();
    // One byte more than allowed is enough for the engine to refuse the text.
    let limit = u64::try_from(MAX_TEXT_BYTES).ok()? + 1;
    pipe.take(limit).read_to_end(&mut bytes).ok()?;
    // A cut in the middle of a character must not turn "too large" into "not
    // text", hence the lossy conversion, which never shortens the text.
    Some(ClipText::new(String::from_utf8_lossy(&bytes).into_owned()))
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

    fn settle(&self, done: Done) {
        self.reports.settle();
        done();
    }

    fn status(&self) -> BackendStatus {
        let health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        BackendStatus {
            name: "data-control",
            health: health.clone(),
            extension: None,
        }
    }
}

impl Drop for DataControl {
    fn drop(&mut self) {
        self.watcher.cancel();
    }
}
