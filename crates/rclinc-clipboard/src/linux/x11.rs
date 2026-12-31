//! X11 and XWayland.
//!
//! arboard reads, writes and keeps offering the written text. It cannot list
//! formats or notify about changes, so a second connection does that: XFixes
//! announces new clipboard owners, and the owner tells its formats. Images do without
//! arboard, see [`super::x11_image`].

use std::{
    collections::VecDeque,
    thread,
    time::{Duration, Instant},
};

use arboard::Clipboard;
use rclinc_core::{ClipText, Image, Sensitivity};
use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        Event,
        xfixes::{ConnectionExt as _, SelectionEventMask},
        xproto::{Atom, AtomEnum, ConnectionExt as _, EventMask, Property, Window},
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use super::{
    Content, SENSITIVE_MIME, judge,
    x11_image::{Arrival, Offer, Problem, Reading, atom, create_window},
};
use crate::{
    ClipboardBackend, ClipboardChange, CopiedImage, Health, OnChange,
    worker::{self, CHECK_INTERVAL, Platform},
};

/// How long a clipboard owner may take to list its formats.
const TARGETS_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) fn open(on_change: OnChange, images: bool) -> Result<Box<dyn ClipboardBackend>, String> {
    worker::start("x11", CHECK_INTERVAL, move || X11::open(images), on_change)
}

struct X11 {
    /// Must stay alive: it answers paste requests for the text we wrote.
    clipboard: Clipboard,
    /// The same for images. `None` if they are to be left alone.
    offer: Option<Offer>,
    connection: RustConnection,
    screen: usize,
    window: Window,
    atoms: Atoms,
    /// A new owner was announced and not dealt with yet.
    owner_changed: bool,
    /// What has arrived for our windows.
    arrivals: VecDeque<(Window, Arrival)>,
    /// The connection to the display is gone.
    broken: Option<String>,
}

struct Atoms {
    clipboard: Atom,
    targets: Atom,
    sensitive: Atom,
    property: Atom,
    png: Atom,
}

impl X11 {
    fn open(images: bool) -> Result<Self, String> {
        let clipboard = Clipboard::new().map_err(|error| error.to_string())?;
        Self::connect(clipboard, images).map_err(|error| error.to_string())
    }

    fn connect(clipboard: Clipboard, images: bool) -> Result<Self, Problem> {
        let offer = images.then(Offer::new).transpose()?;
        let (connection, screen) = x11rb::connect(None)?;
        let atoms = Atoms {
            clipboard: atom(&connection, "CLIPBOARD")?,
            targets: atom(&connection, "TARGETS")?,
            sensitive: atom(&connection, SENSITIVE_MIME)?,
            property: atom(&connection, "RCLINC_TARGETS")?,
            png: atom(&connection, "image/png")?,
        };
        let window = create_window(&connection, screen, EventMask::NO_EVENT)?;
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
            offer,
            connection,
            screen,
            window,
            atoms,
            owner_changed: false,
            arrivals: VecDeque::new(),
            broken: None,
        })
    }

    /// Processes all waiting events.
    fn process_events(&mut self) {
        loop {
            match self.connection.poll_for_event() {
                Ok(Some(Event::XfixesSelectionNotify(event)))
                    if event.selection == self.atoms.clipboard =>
                {
                    // Our own image is no news. Only the last owner counts.
                    let own = self.offer.as_ref().map(Offer::window);
                    self.owner_changed = own != Some(event.owner);
                }
                Ok(Some(Event::SelectionNotify(event))) => {
                    let arrival = Arrival::Answer(event.property);
                    self.arrivals.push_back((event.requestor, arrival));
                }
                Ok(Some(Event::PropertyNotify(event))) if event.state == Property::NEW_VALUE => {
                    self.arrivals.push_back((event.window, Arrival::Piece));
                }
                Ok(Some(_)) => {}
                Ok(None) => return,
                Err(error) => {
                    self.broken = Some(error.to_string());
                    return;
                }
            }
        }
    }

    /// Waits for something to arrive for this window. `None` once `is_late`, or if there is
    /// a new owner.
    fn wait(&mut self, window: Window, is_late: impl Fn() -> bool) -> Option<Arrival> {
        loop {
            self.process_events();
            // Others are late answers to something that has been given up.
            while let Some((of, arrival)) = self.arrivals.pop_front() {
                if of == window {
                    return Some(arrival);
                }
            }
            if self.broken.is_some() || self.owner_changed || is_late() {
                return None;
            }
            thread::sleep(Duration::from_millis(5));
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
        let property = match self.wait(self.window, || Instant::now() >= deadline)? {
            Arrival::Answer(NONE) | Arrival::Piece => return None,
            Arrival::Answer(property) => property,
        };
        let reply = self
            .connection
            .get_property(true, self.window, property, AtomEnum::ATOM, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        reply.value32().map(Iterator::collect)
    }

    /// What these formats are. Asks for their names, but only for those of images and files.
    fn judge(&self, formats: &[Atom]) -> Content {
        if self.offer.is_none() {
            return Content::Text;
        }
        // All at once, then all answers.
        let requests: Vec<_> = formats
            .iter()
            .filter_map(|format| self.connection.get_atom_name(*format).ok())
            .collect();
        let names: Vec<_> = requests
            .into_iter()
            .filter_map(|request| String::from_utf8(request.reply().ok()?.name).ok())
            .collect();
        judge(&names)
    }

    fn read_image(&mut self) -> Result<Option<ClipboardChange>, Problem> {
        let atoms = &self.atoms;
        let mut reading =
            Reading::start(&self.connection, self.screen, atoms.clipboard, atoms.png)?;
        let result = loop {
            let Some(arrival) = self.wait(reading.window(), || reading.is_late()) else {
                break Ok(None);
            };
            match reading.go_on(&self.connection, arrival) {
                Ok(None) => {}
                result => break result,
            }
        };
        reading.end(&self.connection);
        let image = result?.and_then(CopiedImage::from_result);
        Ok(image.map(CopiedImage::into_change))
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
            Some(formats) => match self.judge(&formats) {
                Content::Text => Sensitivity::NotSensitive,
                Content::Image => {
                    let change = self.read_image().unwrap_or_else(|problem| {
                        tracing::debug!("cannot read the copied image: {problem}");
                        None
                    });
                    self.process_events();
                    return change.filter(|_| !self.owner_changed);
                }
                Content::Nothing => return None,
            },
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

    fn handles_images(&self) -> bool {
        self.offer.is_some()
    }

    fn write_image(&mut self, image: &Image) -> Result<(), String> {
        let offer = self.offer.as_ref().ok_or("it does not take images")?;
        offer.set(image.data()).map_err(|error| error.to_string())
    }

    fn health(&self) -> Health {
        match &self.broken {
            None => Health::Good,
            Some(problem) => Health::Degraded(format!("lost the X11 display: {problem}")),
        }
    }
}
