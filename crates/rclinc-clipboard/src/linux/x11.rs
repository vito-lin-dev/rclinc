//! X11 and XWayland.
//!
//! arboard reads, writes and keeps offering the written text. It cannot list
//! formats or notify about changes, so a second connection does that: XFixes
//! announces new clipboard owners, and the owner tells its formats.

use std::{
    thread,
    time::{Duration, Instant},
};

use arboard::Clipboard;
use rclinc_core::{ClipText, Sensitivity};
use x11rb::{
    COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        Event,
        xfixes::{ConnectionExt as _, SelectionEventMask},
        xproto::{Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, Window, WindowClass},
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use super::SENSITIVE_MIME;
use crate::{
    ClipboardBackend, ClipboardChange, Health, OnChange,
    worker::{self, CHECK_INTERVAL, Platform},
};

/// How long a clipboard owner may take to list its formats.
const TARGETS_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) fn open(on_change: OnChange) -> Result<Box<dyn ClipboardBackend>, String> {
    worker::start("x11", CHECK_INTERVAL, X11::open, on_change)
}

struct X11 {
    /// Must stay alive: it answers paste requests for the text we wrote.
    clipboard: Clipboard,
    connection: RustConnection,
    window: Window,
    atoms: Atoms,
    /// A new owner was announced and not dealt with yet.
    owner_changed: bool,
    /// The connection to the display is gone.
    broken: Option<String>,
}

struct Atoms {
    clipboard: Atom,
    targets: Atom,
    sensitive: Atom,
    property: Atom,
}

impl X11 {
    fn open() -> Result<Self, String> {
        let clipboard = Clipboard::new().map_err(|error| error.to_string())?;
        Self::connect(clipboard).map_err(|error| error.to_string())
    }

    fn connect(clipboard: Clipboard) -> Result<Self, Box<dyn std::error::Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection
            .setup()
            .roots
            .get(screen)
            .ok_or("no such screen")?
            .root;
        let atom = |name: &str| -> Result<Atom, Box<dyn std::error::Error>> {
            Ok(connection
                .intern_atom(false, name.as_bytes())?
                .reply()?
                .atom)
        };
        let atoms = Atoms {
            clipboard: atom("CLIPBOARD")?,
            targets: atom("TARGETS")?,
            sensitive: atom(SENSITIVE_MIME)?,
            property: atom("RCLINC_TARGETS")?,
        };
        let window = connection.generate_id()?;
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
        connection.xfixes_query_version(5, 0)?.reply()?;
        connection
            .xfixes_select_selection_input(
                window,
                atoms.clipboard,
                SelectionEventMask::SET_SELECTION_OWNER,
            )?
            .check()?;
        Ok(Self {
            clipboard,
            connection,
            window,
            atoms,
            owner_changed: false,
            broken: None,
        })
    }

    /// Processes all waiting events. Returns the property of an answer to our
    /// request for the formats, if one is among them.
    fn process_events(&mut self) -> Option<Atom> {
        let mut answer = None;
        loop {
            match self.connection.poll_for_event() {
                Ok(Some(Event::XfixesSelectionNotify(event)))
                    if event.selection == self.atoms.clipboard =>
                {
                    self.owner_changed = true;
                }
                Ok(Some(Event::SelectionNotify(event))) => answer = Some(event.property),
                Ok(Some(_)) => {}
                Ok(None) => return answer,
                Err(error) => {
                    self.broken = Some(error.to_string());
                    return answer;
                }
            }
        }
    }

    /// Asks the clipboard owner for its formats. `None` if it does not tell.
    fn formats(&mut self) -> Option<Vec<Atom>> {
        let atoms = &self.atoms;
        self.connection
            .convert_selection(
                self.window,
                atoms.clipboard,
                atoms.targets,
                atoms.property,
                CURRENT_TIME,
            )
            .ok()?;
        self.connection.sync().ok()?;
        let deadline = Instant::now() + TARGETS_TIMEOUT;
        let property = loop {
            if let Some(property) = self.process_events() {
                break property;
            }
            if self.broken.is_some() || Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(5));
        };
        if property == NONE {
            return None;
        }
        let reply = self
            .connection
            .get_property(true, self.window, property, AtomEnum::ATOM, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        reply.value32().map(Iterator::collect)
    }
}

impl Platform for X11 {
    fn changed(&mut self) -> bool {
        self.process_events();
        std::mem::take(&mut self.owner_changed)
    }

    fn read(&mut self) -> Option<ClipboardChange> {
        let sensitivity = match self.formats() {
            Some(formats) if formats.contains(&self.atoms.sensitive) => {
                return Some(ClipboardChange {
                    text: ClipText::new(""),
                    image: None,
                    sensitivity: Sensitivity::Sensitive,
                });
            }
            Some(_) => Sensitivity::NotSensitive,
            None => Sensitivity::Unknown,
        };
        // Fails for anything but text.
        let text = ClipText::new(self.clipboard.get_text().ok()?);
        self.process_events();
        if self.owner_changed {
            // The text may belong to a newer owner than the formats that were
            // checked. The next check looks at both again.
            return None;
        }
        Some(ClipboardChange {
            text,
            image: None,
            sensitivity,
        })
    }

    fn write(&mut self, text: &ClipText) -> Result<(), String> {
        self.clipboard
            .set_text(text.as_str())
            .map_err(|error| error.to_string())
    }

    fn health(&self) -> Health {
        match &self.broken {
            None => Health::Good,
            Some(problem) => Health::Degraded(format!("lost the X11 display: {problem}")),
        }
    }
}
