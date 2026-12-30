//! The Windows clipboard.
//!
//! A message-only window on its own thread is told about every change. All
//! clipboard access happens on that thread.

use std::{
    ptr::{null, null_mut},
    slice,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, SendError, Sender, TryRecvError, channel},
    },
    thread,
    time::{Duration, Instant},
};

use rclinc_core::{ClipText, Sensitivity};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HANDLE, HWND},
    System::{
        DataExchange::{
            AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
            GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
            RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        Ole::CF_UNICODETEXT,
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetMessageW, HWND_MESSAGE, KillTimer, MSG, PostMessageW,
        SetTimer, WM_APP, WM_CLIPBOARDUPDATE, WM_TIMER,
    },
};

use crate::{
    BackendStatus, ClipboardBackend, ClipboardChange, Done, Health, OnChange, WriteError,
    line_breaks::{OwnWrite, meaning},
    testing::Marking,
};

/// Another program may hold the clipboard open for a moment.
const OPEN_ATTEMPTS: u32 = 5;
const OPEN_PAUSE: Duration = Duration::from_millis(20);

/// How long the clipboard has to stay unchanged before we read it.
///
/// Many programs copy in two steps: they first only promise a text, and then open the
/// clipboard again to hand it over. Everything that uses OLE does so, for example .NET and
/// PowerShell. If we open the clipboard in between and ask for the text, we wait for the
/// program while it waits for the clipboard, until it gives up and reports an error.
const QUIET: Duration = Duration::from_millis(100);

/// Read after this time even if the clipboard keeps changing.
const LONGEST_WAIT: Duration = Duration::from_millis(500);

/// The timer that ends the wait.
const TIMER: usize = 1;

/// Tells the clipboard thread to look at its queue.
const WAKE: u32 = WM_APP;

const TEXT_FORMAT: u32 = CF_UNICODETEXT as u32;

/// Marks content that clipboard monitors must not process.
const EXCLUDE_FORMAT: &str = "ExcludeClipboardContentFromMonitorProcessing";

/// What the thread is asked to do.
enum Job {
    Write(ClipText),
    /// Call this. The request comes after the messages about earlier changes.
    Settle(Done),
}

struct WindowsClipboard {
    queue: Sender<Job>,
    /// The window handle as a number, since raw pointers cannot be shared.
    window: isize,
    health: Arc<Mutex<Health>>,
}

pub(crate) fn open(
    on_change: OnChange,
    exclude_from_history: bool,
) -> Result<Box<dyn ClipboardBackend>, String> {
    let (queue, incoming) = channel();
    let (opened, result) = channel();
    let health = Arc::new(Mutex::new(Health::Good));
    let shared_health = health.clone();
    let run = move || match Listener::new(exclude_from_history) {
        Ok(mut listener) => {
            let _ = opened.send(Ok(listener.window as isize));
            listener.run(&incoming, &on_change, &shared_health);
        }
        Err(problem) => {
            let _ = opened.send(Err(problem));
        }
    };
    thread::Builder::new()
        .name("clipboard-windows".to_owned())
        .spawn(run)
        .map_err(|error| format!("windows: {error}"))?;
    let window = result
        .recv()
        .unwrap_or_else(|_| Err("the clipboard thread crashed".to_owned()))
        .map_err(|problem| format!("windows: {problem}"))?;
    Ok(Box::new(WindowsClipboard {
        queue,
        window,
        health,
    }))
}

impl WindowsClipboard {
    fn wake(&self) -> bool {
        // SAFETY: the call takes no pointers to our memory. If the window no
        // longer exists, it fails without any effect.
        unsafe { PostMessageW(self.window as HWND, WAKE, 0, 0) != 0 }
    }
}

impl ClipboardBackend for WindowsClipboard {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        if self.queue.send(Job::Write(text.clone())).is_ok() && self.wake() {
            Ok(())
        } else {
            Err(WriteError("the clipboard thread has ended".to_owned()))
        }
    }

    fn settle(&self, done: Done) {
        match self.queue.send(Job::Settle(done)) {
            Ok(()) => {
                self.wake();
            }
            // Without the thread there will be no more reports.
            Err(SendError(Job::Settle(done))) => done(),
            Err(SendError(Job::Write(_))) => {}
        }
    }

    fn status(&self) -> BackendStatus {
        let health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        BackendStatus {
            name: "windows",
            health: health.clone(),
            extension: None,
        }
    }
}

impl Drop for WindowsClipboard {
    fn drop(&mut self) {
        // The thread notices the closed queue when it wakes up.
        self.queue = channel().0;
        self.wake();
    }
}

/// Registered formats with a special meaning.
struct Formats {
    /// Present: do not process at all.
    exclude: u32,
    /// Zero: keep out of the history.
    history: u32,
    /// Zero: keep out of the cloud.
    cloud: u32,
}

struct Listener {
    window: HWND,
    formats: Formats,
    exclude_from_history: bool,
    /// Our last write and the sequence number it led to, as long as nothing else has been
    /// copied since.
    own_write: Option<(u32, OwnWrite)>,
    /// When the first change happened that we have not read yet.
    unread_since: Option<Instant>,
}

/// UTF-16 with a terminating zero.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn register(name: &str) -> Result<u32, String> {
    let wide_name = wide(name);
    // SAFETY: the pointer is valid during the call and the text is terminated.
    match unsafe { RegisterClipboardFormatW(wide_name.as_ptr()) } {
        0 => Err(format!("cannot register the clipboard format {name}")),
        format => Ok(format),
    }
}

/// Creates a window that is never shown and belongs to the calling thread.
fn create_window() -> Result<HWND, String> {
    // "STATIC" is a window class that always exists. Messages are taken from the
    // queue directly, so no window procedure of our own is needed.
    let class = wide("STATIC");
    // SAFETY: class name valid and terminated; all other pointers may be null
    // according to the documentation of CreateWindowExW.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    };
    if window.is_null() {
        return Err("cannot create the clipboard window".to_owned());
    }
    Ok(window)
}

/// Copies the way other programs do. The backend does not know that it was us.
pub(crate) fn copy_like_others(text: &str, marking: Marking) -> Result<(), String> {
    let window = create_window()?;
    let copy = || {
        let bytes: Vec<u8> = wide(text).into_iter().flat_map(u16::to_ne_bytes).collect();
        let clipboard = OpenedClipboard::open(window)?;
        clipboard.empty()?;
        match marking {
            Marking::None => {}
            Marking::Sensitive => clipboard.set(register(EXCLUDE_FORMAT)?, &[0; 4])?,
            Marking::FormatsHidden => return Err("Windows always tells the formats".to_owned()),
        }
        clipboard.set(TEXT_FORMAT, &bytes)
    };
    let result = copy();
    // SAFETY: the window belongs to this thread and is not used afterwards.
    unsafe { DestroyWindow(window) };
    result
}

/// Pastes the way other programs do.
pub(crate) fn paste_like_others() -> Result<String, String> {
    let window = create_window()?;
    let paste = || {
        let bytes = OpenedClipboard::open(window)?.data(TEXT_FORMAT);
        bytes
            .map(|bytes| decode_text(&bytes))
            .ok_or("there is no text".to_owned())
    };
    let result = paste();
    // SAFETY: the window belongs to this thread and is not used afterwards.
    unsafe { DestroyWindow(window) };
    result
}

/// Copies in two steps, like programs that use OLE: promises a text, and hands it over a
/// moment later. Meanwhile it answers nobody who asks for the text.
pub(crate) fn copy_in_two_steps(text: &str) -> Result<(), String> {
    /// Shorter than [`QUIET`]. Without a pause it would depend on luck who is faster.
    const BETWEEN: Duration = Duration::from_millis(30);
    /// As often as .NET tries.
    const ATTEMPTS: u32 = 10;

    let window = create_window()?;
    let copy = || {
        let clipboard = OpenedClipboard::open(window)?;
        clipboard.empty()?;
        // SAFETY: the clipboard is open. No data means that it follows later.
        unsafe { SetClipboardData(TEXT_FORMAT, null_mut()) };
        drop(clipboard);
        thread::sleep(BETWEEN);
        let bytes: Vec<u8> = wide(text).into_iter().flat_map(u16::to_ne_bytes).collect();
        let mut result = Err(String::new());
        for _ in 0..ATTEMPTS {
            result = OpenedClipboard::open(window);
            if result.is_ok() {
                break;
            }
        }
        let clipboard = result?;
        clipboard.empty()?;
        clipboard.set(TEXT_FORMAT, &bytes)
    };
    let result = copy();
    // SAFETY: the window belongs to this thread and is not used afterwards.
    unsafe { DestroyWindow(window) };
    result
}

impl Listener {
    fn new(exclude_from_history: bool) -> Result<Self, String> {
        let formats = Formats {
            exclude: register(EXCLUDE_FORMAT)?,
            history: register("CanIncludeInClipboardHistory")?,
            cloud: register("CanUploadToCloudClipboard")?,
        };
        let window = create_window()?;
        let listener = Self {
            window,
            formats,
            exclude_from_history,
            own_write: None,
            unread_since: None,
        };
        // SAFETY: the window was created above and belongs to this thread.
        if unsafe { AddClipboardFormatListener(window) } == 0 {
            return Err("cannot listen for clipboard changes".to_owned());
        }
        Ok(listener)
    }

    /// Handles messages until the backend is dropped.
    fn run(&mut self, incoming: &Receiver<Job>, on_change: &OnChange, health: &Mutex<Health>) {
        let set_health = |problem: Option<String>| {
            *health.lock().unwrap_or_else(PoisonError::into_inner) = match problem {
                None => Health::Good,
                Some(problem) => Health::Degraded(problem),
            };
        };
        loop {
            // SAFETY: MSG is a plain C struct for which all zeros is valid.
            let mut message: MSG = unsafe { std::mem::zeroed() };
            // SAFETY: `message` is valid for writing and the window belongs to
            // this thread.
            if unsafe { GetMessageW(&mut message, self.window, 0, 0) } <= 0 {
                set_health(Some("the message loop ended".to_owned()));
                return;
            }
            match message.message {
                WM_CLIPBOARDUPDATE if self.wait_for_quiet() => continue,
                WM_CLIPBOARDUPDATE | WM_TIMER => {
                    if self.unread_since.take().is_none() {
                        continue;
                    }
                    // SAFETY: the window belongs to this thread. Without such a timer the
                    // call fails without any effect.
                    unsafe { KillTimer(self.window, TIMER) };
                    match self.read() {
                        Ok(change) => {
                            set_health(None);
                            change.into_iter().for_each(|change| on_change(change));
                        }
                        Err(problem) => set_health(Some(problem)),
                    }
                }
                WAKE => {}
                _ => continue,
            }
            if self.unread_since.is_some() {
                // The jobs came after a change that has to be read first. They stay in the
                // queue until then.
                continue;
            }
            loop {
                match incoming.try_recv() {
                    Ok(Job::Write(text)) => set_health(self.write(&text).err()),
                    Ok(Job::Settle(done)) => done(),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
        }
    }

    /// Starts to wait after a change, or waits again. Returns `false` if the change has to be
    /// read at once.
    fn wait_for_quiet(&mut self) -> bool {
        let since = *self.unread_since.get_or_insert_with(Instant::now);
        let wait = QUIET.min(LONGEST_WAIT.saturating_sub(since.elapsed()));
        let milliseconds = u32::try_from(wait.as_millis()).unwrap_or(0);
        // SAFETY: the window belongs to this thread, and there is no callback. A timer with
        // the same number is replaced.
        milliseconds > 0 && unsafe { SetTimer(self.window, TIMER, milliseconds, None) != 0 }
    }

    fn read(&mut self) -> Result<Option<ClipboardChange>, String> {
        let clipboard = OpenedClipboard::open(self.window)?;
        // SAFETY: the function has no preconditions.
        let sequence = unsafe { GetClipboardSequenceNumber() };
        let own_write = self.own_write.take();
        if let Some((own, write)) = &own_write
            && *own == sequence
        {
            let text = write.text().clone();
            self.own_write = own_write;
            return Ok(Some(ClipboardChange {
                text,
                image: None,
                sensitivity: Sensitivity::NotSensitive,
            }));
        }
        if !clipboard.has(TEXT_FORMAT) {
            return Ok(None);
        }
        let is_sensitive = clipboard.has(self.formats.exclude)
            || clipboard.forbids(self.formats.history)
            || clipboard.forbids(self.formats.cloud);
        if is_sensitive {
            return Ok(Some(ClipboardChange {
                text: ClipText::new(""),
                image: None,
                sensitivity: Sensitivity::Sensitive,
            }));
        }
        let bytes = clipboard
            .data(TEXT_FORMAT)
            .ok_or("cannot read the clipboard text")?;
        let read = ClipText::new(decode_text(&bytes));
        // The same content again, for example from a clipboard manager, is no new copy.
        self.own_write = own_write.filter(|(_, own)| own.is(read.as_str()));
        let own = self.own_write.as_ref().map(|(_, own)| own);
        Ok(Some(ClipboardChange {
            text: meaning(read, own),
            image: None,
            sensitivity: Sensitivity::NotSensitive,
        }))
    }

    fn write(&mut self, text: &ClipText) -> Result<(), String> {
        let own = OwnWrite::new(text);
        let units = wide(own.on_clipboard());
        let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_ne_bytes()).collect();
        let clipboard = OpenedClipboard::open(self.window)?;
        clipboard.empty()?;
        if self.exclude_from_history {
            // The presence of the format counts, not its content. It goes first
            // so that the text is never there without it.
            clipboard.set(self.formats.exclude, &[0; 4])?;
        }
        clipboard.set(TEXT_FORMAT, &bytes)?;
        drop(clipboard);
        // SAFETY: the function has no preconditions.
        let sequence = unsafe { GetClipboardSequenceNumber() };
        self.own_write = Some((sequence, own));
        Ok(())
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread and is not used afterwards.
        unsafe {
            RemoveClipboardFormatListener(self.window);
            DestroyWindow(self.window);
        }
    }
}

/// Text up to the terminating zero.
fn decode_text(bytes: &[u8]) -> String {
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair))
        .take_while(|unit| *unit != 0);
    char::decode_utf16(units)
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Exclusive access to the clipboard until dropped.
struct OpenedClipboard;

impl OpenedClipboard {
    fn open(window: HWND) -> Result<Self, String> {
        for attempt in 1..=OPEN_ATTEMPTS {
            // SAFETY: the window belongs to this thread.
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Self);
            }
            if attempt < OPEN_ATTEMPTS {
                thread::sleep(OPEN_PAUSE);
            }
        }
        Err("another program keeps the clipboard open".to_owned())
    }

    fn has(&self, format: u32) -> bool {
        // SAFETY: the function has no preconditions.
        unsafe { IsClipboardFormatAvailable(format) != 0 }
    }

    /// Whether a permission format is present and does not clearly say yes.
    fn forbids(&self, format: u32) -> bool {
        self.has(format)
            && self.data(format).is_none_or(|bytes| {
                bytes
                    .first_chunk::<4>()
                    .is_none_or(|value| u32::from_ne_bytes(*value) == 0)
            })
    }

    /// Copies the data stored under `format`, which must be a memory format.
    fn data(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open while `self` exists, so the handle stays
        // valid until the end of this function. The formats asked for hold
        // global memory. GlobalSize gives the size of the locked block, and
        // nothing writes to it while the clipboard is open.
        unsafe {
            let handle = GetClipboardData(format);
            if handle.is_null() {
                return None;
            }
            let pointer = GlobalLock(handle).cast::<u8>();
            if pointer.is_null() {
                return None;
            }
            let bytes = slice::from_raw_parts(pointer, GlobalSize(handle)).to_vec();
            GlobalUnlock(handle);
            Some(bytes)
        }
    }

    fn empty(&self) -> Result<(), String> {
        // SAFETY: the clipboard is open while `self` exists.
        if unsafe { EmptyClipboard() } == 0 {
            return Err("cannot empty the clipboard".to_owned());
        }
        Ok(())
    }

    fn set(&self, format: u32, bytes: &[u8]) -> Result<(), String> {
        // SAFETY: the block is allocated with the size that is copied into it
        // and locked while it is written. SetClipboardData takes ownership if it
        // succeeds; only if it fails do we free the block.
        unsafe {
            let handle: HANDLE = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if handle.is_null() {
                return Err("out of memory".to_owned());
            }
            let pointer = GlobalLock(handle).cast::<u8>();
            if pointer.is_null() {
                GlobalFree(handle);
                return Err("cannot lock memory".to_owned());
            }
            pointer.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            GlobalUnlock(handle);
            if SetClipboardData(format, handle).is_null() {
                GlobalFree(handle);
                return Err("the clipboard refused the text".to_owned());
            }
        }
        Ok(())
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: this value only exists while the clipboard is open.
        unsafe { CloseClipboard() };
    }
}
