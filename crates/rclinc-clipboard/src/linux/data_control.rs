//! Wayland compositors with a data-control protocol, such as KDE Plasma,
//! Sway and Hyprland.
//!
//! The compositor announces every new selection together with its formats, so
//! nothing has to be polled.

use std::{
    io::Read,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc::channel,
    },
    thread,
};

use arboard::Clipboard;
use rclinc_core::{ClipText, Image, ImageData, MAX_IMAGE_BYTES, MAX_TEXT_BYTES, Sensitivity};
use rclinc_image::ImageError;
use wl_clipboard_rs::{
    copy::{MimeSource, MimeType, Options, Source},
    paste::Seat,
    watch::{CancelHandle, ClipboardEvent, ClipboardType, Offer, Watcher},
};

use super::{Content, PNG_MIME, SENSITIVE_MIME, TEXT_MIMES, judge};
use crate::{
    BackendStatus, ClipboardBackend, ClipboardChange, CopiedImage, Done, Health, OnChange,
    WriteError, reports::Reports,
};

struct DataControl {
    /// Must stay alive: it answers paste requests for the text we wrote.
    clipboard: Mutex<Clipboard>,
    health: Arc<Mutex<Health>>,
    reports: Arc<Reports>,
    watcher: CancelHandle,
    images: bool,
    /// How many images were written so far.
    image_writes: AtomicU64,
    written: Written,
}

/// The number of the last image that was written, and what to call once it is offered.
type Written = Arc<Mutex<Option<(u64, Done)>>>;

/// Offered next to our images, so that we recognise them. Only the name matters. It ends with
/// the number of the image.
fn own_mime() -> String {
    format!("application/x-rclinc-{}-", std::process::id())
}

pub(crate) fn open(on_change: OnChange, images: bool) -> Result<Box<dyn ClipboardBackend>, String> {
    let health = Arc::new(Mutex::new(Health::Good));
    let shared_health = health.clone();
    let reports = Arc::new(Reports::new(on_change));
    let shared_reports = reports.clone();
    let written = Written::default();
    let shared_written = written.clone();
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
        let watched = watch(&mut watcher, &shared_reports, images, &shared_written);
        if let Err(problem) = watched {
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
        images,
        image_writes: AtomicU64::new(0),
        written,
    }))
}

/// Reports changes until cancelled.
fn watch(
    watcher: &mut Watcher,
    reports: &Arc<Reports>,
    images: bool,
    written: &Written,
) -> Result<(), String> {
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
            report(&mime_types, &mut offer, reports, images, written);
        }
    }
    Ok(())
}

fn report(
    mime_types: &[String],
    offer: &mut Offer<'_>,
    reports: &Arc<Reports>,
    images: bool,
    written: &Written,
) {
    // Whatever was on its way has been replaced, also by an image of our own.
    let ticket = reports.begin();
    let prefix = own_mime();
    let own = mime_types
        .iter()
        .find_map(|mime| mime.strip_prefix(&prefix));
    if let Some(number) = own.filter(|_| images) {
        let mut waiting = written.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = waiting.take_if(|(last, _)| number == last.to_string());
        if let Some((_, written)) = waiting {
            written();
        }
        return;
    }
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
    let content = if images {
        judge(mime_types)
    } else {
        Content::Text
    };
    let mime = match content {
        Content::Text => TEXT_MIMES.into_iter().find(offers),
        Content::Image => Some(PNG_MIME),
        Content::Nothing => None,
    };
    let Some(mime) = mime else {
        return;
    };
    let Ok(pipe) = offer.receive(mime) else {
        return;
    };
    // The other program decides how long this takes. Meanwhile we have to hear about
    // newer changes, hence a thread of its own.
    let reports = reports.clone();
    let read = move || {
        let change = if content == Content::Image {
            read_image(pipe).map(CopiedImage::into_change)
        } else {
            read(pipe).map(|text| ClipboardChange {
                text,
                image: None,
                sensitivity: Sensitivity::NotSensitive,
            })
        };
        if let Some(change) = change {
            reports.finish(ticket, change);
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

fn read_image(pipe: impl Read) -> Option<CopiedImage> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_IMAGE_BYTES).ok()? + 1;
    let read = pipe.take(limit).read_to_end(&mut bytes);
    let data = rclinc_image::settle(ImageData::new(bytes));
    read.ok()?;
    if data.len() > MAX_IMAGE_BYTES {
        return CopiedImage::from_result(Err(ImageError::TooLarge));
    }
    CopiedImage::from_png(data)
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

    fn handles_images(&self) -> bool {
        self.images
    }

    /// Without arboard, which only takes pixels. The library keeps the bytes in memory and
    /// answers other programs on a thread that ends when somebody copies something else.
    fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
        let number = self.image_writes.fetch_add(1, Ordering::Relaxed);
        // Before the image, or it could be offered before this is known.
        *self.written.lock().unwrap_or_else(PoisonError::into_inner) = Some((number, written));
        let source = |bytes: &[u8], mime: String| MimeSource {
            source: Source::Bytes(bytes.into()),
            mime_type: MimeType::Specific(mime),
        };
        let sources = vec![
            source(image.data().as_bytes(), PNG_MIME.to_owned()),
            source(b"", format!("{}{number}", own_mime())),
        ];
        Options::new()
            .copy_multi(sources)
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
