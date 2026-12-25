//! Another X11 program that owns the clipboard, for tests.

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

use super::SENSITIVE_MIME;
use crate::testing::Marking;

type Problem = Box<dyn std::error::Error + Send + Sync>;

/// Offers a text until dropped, like a program that stays open after a copy.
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
    text: String,
    marking: Marking,
    targets: Atom,
    utf8: Atom,
    sensitive: Atom,
}

pub(crate) fn copy(text: &str, marking: Marking) -> Result<Copied, String> {
    let owner = Owner::new(text.to_owned(), marking).map_err(|error| error.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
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

impl Owner {
    fn new(text: String, marking: Marking) -> Result<Self, Problem> {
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
        let (utf8, sensitive) = (atom("UTF8_STRING")?, atom(SENSITIVE_MIME)?);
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
            text,
            marking,
            targets,
            utf8,
            sensitive,
        })
    }

    fn answer(&self, request: &SelectionRequestEvent) -> Result<(), Problem> {
        let (window, property) = (request.requestor, request.property);
        let known = if request.target == self.targets {
            let mut formats = vec![self.targets, self.utf8];
            if self.marking == Marking::Sensitive {
                formats.push(self.sensitive);
            }
            self.connection.change_property32(
                PropMode::REPLACE,
                window,
                property,
                AtomEnum::ATOM,
                &formats,
            )?;
            self.marking != Marking::FormatsHidden
        } else {
            let data = match request.target {
                target if target == self.utf8 => self.text.as_bytes(),
                target if target == self.sensitive => b"secret",
                _ => b"",
            };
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
