//! Images on X11, in both directions.
//!
//! arboard only takes and gives uncompressed pixels, and hands everything over in one piece,
//! which the X server refuses for large images. Here they stay PNG files, and large ones go in
//! pieces, as the ICCCM calls for ("INCR").

use std::{
    mem,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use rclinc_core::{ImageData, MAX_IMAGE_BYTES};
use rclinc_image::ImageError;
use x11rb::{
    COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _,
            CreateWindowAux, EventMask, PropMode, Property, SELECTION_NOTIFY_EVENT,
            SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

pub(super) type Problem = Box<dyn std::error::Error>;

/// Size of the pieces. Everything that is not larger goes at once.
const PIECE: usize = 256 * 1024;

/// How many large images may be on their way to other programs at the same time.
const MAX_TRANSFERS: usize = 8;

/// How long another program may take until the next piece of its image is there.
const PATIENCE: Duration = Duration::from_secs(3);

/// A window that nobody sees. X11 needs one for every end of a transfer.
pub(super) fn create_window(
    connection: &RustConnection,
    screen: usize,
    events: EventMask,
) -> Result<Window, Problem> {
    let root = connection
        .setup()
        .roots
        .get(screen)
        .ok_or("no such screen")?
        .root;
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
        &CreateWindowAux::new().event_mask(events),
    )?;
    Ok(window)
}

pub(super) fn atom(connection: &RustConnection, name: &str) -> Result<Atom, Problem> {
    let request = connection.intern_atom(false, name.as_bytes())?;
    Ok(request.reply()?.atom)
}

/// Offers an image to other programs for as long as it is the content of the clipboard.
pub(super) struct Offer {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    connection: RustConnection,
    window: Window,
    atoms: Atoms,
    image: Mutex<Option<ImageData>>,
}

struct Atoms {
    clipboard: Atom,
    targets: Atom,
    png: Atom,
    incr: Atom,
    end: Atom,
}

/// An image that goes in pieces.
struct Transfer {
    requestor: Window,
    property: Atom,
    image: ImageData,
    sent: usize,
}

impl Offer {
    pub(super) fn new() -> Result<Self, Problem> {
        let (connection, screen) = x11rb::connect(None)?;
        let atoms = Atoms {
            clipboard: atom(&connection, "CLIPBOARD")?,
            targets: atom(&connection, "TARGETS")?,
            png: atom(&connection, "image/png")?,
            incr: atom(&connection, "INCR")?,
            end: atom(&connection, "RCLINC_END")?,
        };
        let window = create_window(&connection, screen, EventMask::NO_EVENT)?;
        connection.flush()?;
        let shared = Arc::new(Shared {
            connection,
            window,
            atoms,
            image: Mutex::default(),
        });
        let serving = shared.clone();
        let thread = thread::Builder::new()
            .name("clipboard-x11-image".to_owned())
            .spawn(move || serving.serve())?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// The window that owns the clipboard while the image is in it.
    pub(super) fn window(&self) -> Window {
        self.shared.window
    }

    /// Puts an image into the clipboard.
    pub(super) fn set(&self, image: &ImageData) -> Result<(), Problem> {
        let shared = &self.shared;
        // Locked until both are done, so that nobody is told that there is nothing.
        let mut current = shared.image();
        let clipboard = shared.atoms.clipboard;
        shared
            .connection
            .set_selection_owner(shared.window, clipboard, CURRENT_TIME)?
            .check()?;
        if !shared.is_owner()? {
            return Err("another program took the clipboard".into());
        }
        *current = Some(image.clone());
        Ok(())
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        let shared = &self.shared;
        let end = ClientMessageEvent::new(32, shared.window, shared.atoms.end, [0_u32; 5]);
        let sent = shared
            .connection
            .send_event(false, shared.window, EventMask::NO_EVENT, end)
            .is_ok()
            && shared.connection.flush().is_ok();
        // Without a connection the thread has ended by itself.
        if let Some(thread) = self.thread.take().filter(|_| sent) {
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn image(&self) -> MutexGuard<'_, Option<ImageData>> {
        self.image.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_owner(&self) -> Result<bool, Problem> {
        let request = self.connection.get_selection_owner(self.atoms.clipboard)?;
        Ok(request.reply()?.owner == self.window)
    }

    /// Answers other programs until the end.
    fn serve(&self) {
        let mut transfers: Vec<Transfer> = Vec::new();
        while let Ok(event) = self.connection.wait_for_event() {
            // Errors are about windows of others that are gone. They only concern that program.
            let _ = match event {
                Event::ClientMessage(event) if event.type_ == self.atoms.end => return,
                Event::SelectionRequest(request) => self.answer(&request, &mut transfers),
                Event::SelectionClear(_) => self.clear(),
                Event::PropertyNotify(event) if event.state == Property::DELETE => {
                    self.go_on(event.window, event.atom, &mut transfers)
                }
                Event::DestroyNotify(event) => {
                    transfers.retain(|transfer| transfer.requestor != event.window);
                    Ok(())
                }
                _ => Ok(()),
            };
        }
    }

    /// Somebody else has copied something. This may be old news if we were faster since.
    fn clear(&self) -> Result<(), Problem> {
        let mut image = self.image();
        if !self.is_owner()? {
            image.take();
        }
        Ok(())
    }

    fn answer(
        &self,
        request: &SelectionRequestEvent,
        transfers: &mut Vec<Transfer>,
    ) -> Result<(), Problem> {
        // Very old programs do not name one.
        let property = match request.property {
            NONE => request.target,
            property => property,
        };
        let image = self.image().clone();
        let known = match image {
            Some(_) if request.target == self.atoms.targets => {
                let targets = [self.atoms.targets, self.atoms.png];
                self.connection.change_property32(
                    PropMode::REPLACE,
                    request.requestor,
                    property,
                    AtomEnum::ATOM,
                    &targets,
                )?;
                true
            }
            Some(image) if request.target == self.atoms.png => {
                self.begin(request.requestor, property, image, transfers)?;
                true
            }
            _ => false,
        };
        let notice = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if known { property } else { NONE },
        };
        self.connection
            .send_event(false, request.requestor, EventMask::NO_EVENT, notice)?;
        self.connection.flush()?;
        Ok(())
    }

    fn begin(
        &self,
        requestor: Window,
        property: Atom,
        image: ImageData,
        transfers: &mut Vec<Transfer>,
    ) -> Result<(), Problem> {
        if image.len() <= PIECE {
            self.put(requestor, property, image.as_bytes())?;
            return Ok(());
        }
        // The other side deletes the property whenever it wants the next piece.
        self.watch(
            requestor,
            EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY,
        )?;
        let length = u32::try_from(image.len())?;
        self.connection.change_property32(
            PropMode::REPLACE,
            requestor,
            property,
            self.atoms.incr,
            &[length],
        )?;
        transfers
            .retain(|transfer| (transfer.requestor, transfer.property) != (requestor, property));
        if transfers.len() == MAX_TRANSFERS {
            transfers.remove(0);
        }
        transfers.push(Transfer {
            requestor,
            property,
            image,
            sent: 0,
        });
        Ok(())
    }

    fn go_on(
        &self,
        requestor: Window,
        property: Atom,
        transfers: &mut Vec<Transfer>,
    ) -> Result<(), Problem> {
        let found = transfers
            .iter()
            .position(|transfer| (transfer.requestor, transfer.property) == (requestor, property));
        let Some(index) = found else {
            return Ok(());
        };
        let transfer = &mut transfers[index];
        let rest = &transfer.image.as_bytes()[transfer.sent..];
        let piece = &rest[..rest.len().min(PIECE)];
        // An empty piece is the end.
        self.put(requestor, property, piece)?;
        transfer.sent += piece.len();
        if piece.is_empty() {
            transfers.remove(index);
            if transfers.iter().all(|other| other.requestor != requestor) {
                self.watch(requestor, EventMask::NO_EVENT)?;
            }
        }
        self.connection.flush()?;
        Ok(())
    }

    fn put(&self, window: Window, property: Atom, bytes: &[u8]) -> Result<(), Problem> {
        let kind = self.atoms.png;
        self.connection
            .change_property8(PropMode::REPLACE, window, property, kind, bytes)?;
        Ok(())
    }

    fn watch(&self, window: Window, events: EventMask) -> Result<(), Problem> {
        let events = ChangeWindowAttributesAux::new().event_mask(events);
        self.connection.change_window_attributes(window, &events)?;
        Ok(())
    }
}

/// What happened to the window of a [`Reading`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Arrival {
    /// The owner of the clipboard has answered, with this property.
    Answer(Atom),
    /// The property has a new value.
    Piece,
}

/// An image on its way from another program. It has a window of its own: once that is gone, a
/// program that is still sending gives up, and nothing of it can get into the next image.
pub(super) struct Reading {
    window: Window,
    property: Atom,
    incr: Atom,
    in_pieces: bool,
    bytes: Vec<u8>,
    give_up: Instant,
}

impl Reading {
    pub(super) fn start(
        connection: &RustConnection,
        screen: usize,
        clipboard: Atom,
        png: Atom,
    ) -> Result<Self, Problem> {
        let property = atom(connection, "RCLINC_IMAGE")?;
        let incr = atom(connection, "INCR")?;
        let window = create_window(connection, screen, EventMask::PROPERTY_CHANGE)?;
        connection.convert_selection(window, clipboard, png, property, CURRENT_TIME)?;
        connection.flush()?;
        Ok(Self {
            window,
            property,
            incr,
            in_pieces: false,
            bytes: Vec::new(),
            give_up: Instant::now() + PATIENCE,
        })
    }

    pub(super) fn window(&self) -> Window {
        self.window
    }

    pub(super) fn is_late(&self) -> bool {
        Instant::now() >= self.give_up
    }

    /// Takes what has arrived. Returns the image once it is complete.
    pub(super) fn go_on(
        &mut self,
        connection: &RustConnection,
        arrival: Arrival,
    ) -> Result<Option<Result<ImageData, ImageError>>, Problem> {
        match arrival {
            Arrival::Answer(NONE) => return Err("the owner has no image".into()),
            Arrival::Answer(_) => {
                // Looks at the length first, which comes with an empty reply.
                let request = connection.get_property(
                    false,
                    self.window,
                    self.property,
                    AtomEnum::ANY,
                    0,
                    1,
                )?;
                let reply = request.reply()?;
                if reply.type_ == self.incr {
                    // At least this many. Not every program tells.
                    let length = reply.value32().and_then(|mut values| values.next());
                    let length = usize::try_from(length.unwrap_or(0))?;
                    if length > MAX_IMAGE_BYTES {
                        return Ok(Some(Err(ImageError::TooLarge)));
                    }
                    self.bytes.reserve(length);
                    self.in_pieces = true;
                    // This asks for the first piece.
                    connection.delete_property(self.window, self.property)?;
                    connection.flush()?;
                } else {
                    let length = reply.value.len() + usize::try_from(reply.bytes_after)?;
                    if length > MAX_IMAGE_BYTES {
                        return Ok(Some(Err(ImageError::TooLarge)));
                    }
                    self.take(connection)?;
                    return Ok(Some(Ok(self.finish())));
                }
            }
            Arrival::Piece if self.in_pieces => match self.take(connection)? {
                None => {}
                Some(0) => return Ok(Some(Ok(self.finish()))),
                Some(_) if self.bytes.len() > MAX_IMAGE_BYTES => {
                    return Ok(Some(Err(ImageError::TooLarge)));
                }
                Some(_) => {}
            },
            // Part of the first answer, which is announced separately.
            Arrival::Piece => return Ok(None),
        }
        self.give_up = Instant::now() + PATIENCE;
        Ok(None)
    }

    /// Moves the value of the property here, which asks for the next piece. `None` if there is
    /// no such property.
    fn take(&mut self, connection: &RustConnection) -> Result<Option<usize>, Problem> {
        let request = connection.get_property(
            true,
            self.window,
            self.property,
            AtomEnum::ANY,
            0,
            u32::MAX / 4,
        )?;
        let mut reply = request.reply()?;
        if reply.type_ == NONE {
            return Ok(None);
        }
        self.bytes.append(&mut reply.value);
        Ok(Some(usize::try_from(reply.value_len)?))
    }

    fn finish(&mut self) -> ImageData {
        rclinc_image::settle(ImageData::new(mem::take(&mut self.bytes)))
    }

    pub(super) fn end(self, connection: &RustConnection) {
        // It would be wiped as an image.
        drop(ImageData::new(self.bytes));
        let _ = connection.destroy_window(self.window);
        let _ = connection.flush();
    }
}
