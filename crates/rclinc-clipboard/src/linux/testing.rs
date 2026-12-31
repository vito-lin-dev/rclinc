//! Another program that owns the clipboard, for tests. It is one for X11, also on GNOME, which
//! passes everything on between X11 and Wayland. Other compositors only do so for the program in
//! front, so there it is one for Wayland.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use x11rb::{
    COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
            SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window,
            WindowClass,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use wl_clipboard_rs::copy::{MimeSource, MimeType, Options, Source};

use super::{PNG_MIME, SENSITIVE_MIME};
use crate::testing::Marking;

type Problem = Box<dyn std::error::Error + Send + Sync>;

/// Offers its content until dropped, like a program that stays open after a copy.
pub(crate) struct Copied {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Copied {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Owner {
    connection: RustConnection,
    contents: Vec<(Atom, Vec<u8>)>,
    marking: Marking,
    targets: Atom,
}

pub(crate) fn copy(
    text: Option<&str>,
    png: Option<&[u8]>,
    marking: Marking,
) -> Result<Copied, String> {
    let mut contents = Vec::new();
    contents.extend(text.map(|text| ("UTF8_STRING", text.as_bytes())));
    contents.extend(png.map(|png| (PNG_MIME, png)));
    if marking == Marking::Sensitive {
        contents.push((SENSITIVE_MIME, b"secret"));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let is_gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|name| name == "GNOME");
    if is_set("WAYLAND_DISPLAY") && !is_gnome {
        copy_on_wayland(&contents)?;
        return Ok(Copied { stop, thread: None });
    }
    let owner = Owner::new(&contents, marking).map_err(|error| error.to_string())?;
    let stopped = stop.clone();
    let thread = thread::spawn(move || {
        while !stopped.load(Ordering::Relaxed) {
            match owner.connection.poll_for_event() {
                Ok(Some(Event::SelectionRequest(request))) => {
                    let _ = owner.answer(&request);
                }
                Ok(Some(_)) => {}
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Err(_) => return,
            }
        }
    });
    Ok(Copied {
        stop,
        thread: Some(thread),
    })
}

/// The library answers on a thread of its own until somebody else copies something.
fn copy_on_wayland(contents: &[(&str, &[u8])]) -> Result<(), String> {
    let source = |(name, bytes): &(&str, &[u8])| MimeSource {
        source: Source::Bytes((*bytes).into()),
        mime_type: MimeType::Specific((*name).to_owned()),
    };
    let sources = contents.iter().map(source).collect();
    Options::new()
        .copy_multi(sources)
        .map_err(|error| error.to_string())
}

impl Owner {
    fn new(contents: &[(&str, &[u8])], marking: Marking) -> Result<Self, Problem> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection
            .setup()
            .roots
            .get(screen)
            .ok_or("no such screen")?
            .root;
        let atom = |name: &str| -> Result<Atom, Problem> {
            Ok(connection
                .intern_atom(false, name.as_bytes())?
                .reply()?
                .atom)
        };
        let (clipboard, targets) = (atom("CLIPBOARD")?, atom("TARGETS")?);
        let contents = contents
            .iter()
            .map(|(name, bytes)| Ok((atom(name)?, bytes.to_vec())))
            .collect::<Result<_, Problem>>()?;
        let window: Window = connection.generate_id()?;
        connection.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new(),
        )?;
        connection
            .set_selection_owner(window, clipboard, CURRENT_TIME)?
            .check()?;
        if connection.get_selection_owner(clipboard)?.reply()?.owner != window {
            return Err("another program took the clipboard".into());
        }
        Ok(Self {
            connection,
            contents,
            marking,
            targets,
        })
    }

    fn answer(&self, request: &SelectionRequestEvent) -> Result<(), Problem> {
        let (window, property) = (request.requestor, request.property);
        let known = if request.target == self.targets {
            let mut formats = vec![self.targets];
            formats.extend(self.contents.iter().map(|(format, _)| *format));
            self.connection.change_property32(
                PropMode::REPLACE,
                window,
                property,
                AtomEnum::ATOM,
                &formats,
            )?;
            self.marking != Marking::FormatsHidden
        } else {
            let mut contents = self.contents.iter();
            let data = contents.find(|(format, _)| *format == request.target);
            let data = data.map_or(b"".as_slice(), |(_, bytes)| bytes);
            self.connection.change_property8(
                PropMode::REPLACE,
                window,
                property,
                request.target,
                data,
            )?;
            !data.is_empty()
        };
        let notice = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: window,
            selection: request.selection,
            target: request.target,
            property: if known { property } else { NONE },
        };
        self.connection
            .send_event(false, window, EventMask::NO_EVENT, notice)?;
        self.connection.flush()?;
        Ok(())
    }
}
