//! Checks with images against the clipboard of the machine the tests run on. See
//! `real_clipboard.rs` for the rules; they are the same:
//!
//! ```text
//! RCLINC_REAL_CLIPBOARD=1 cargo test -p rclinc-clipboard --test real_images -- --ignored
//! ```
//!
//! The other programs are the scripting languages that macOS and Windows have, `xclip` for X11 and
//! GNOME, and `wl-clipboard` for other desktops with Wayland. `scripts/on-desktop.sh` starts the
//! desktops.
#![cfg(any(target_os = "linux", target_os = "macos", windows))]
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    cell::RefCell,
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use rclinc_clipboard::{
    BackendOptions, ClipboardBackend, ClipboardChange, CopiedImage, Health, OnChange, open,
    testing::{Copied, ImageKind, Marking, copy, copy_image},
};
use rclinc_core::{Image, ImageData, MAX_IMAGE_BYTES, Sensitivity};
use rclinc_image::Fingerprint;

const PATIENCE: Duration = Duration::from_secs(20);

struct Clipboard {
    backend: Box<dyn ClipboardBackend>,
    reports: Receiver<ClipboardChange>,
    /// The other programs, which go on running like those of a user. If one ends in the moment in
    /// which another one copies something, GNOME may put back what the first one had copied.
    programs: RefCell<Vec<Copied>>,
    /// There is one clipboard for all tests.
    _turn: MutexGuard<'static, ()>,
}

/// Opens the real clipboard, or returns `None` if that is not allowed.
fn real_clipboard() -> Option<Clipboard> {
    static TURN: Mutex<()> = Mutex::new(());
    if std::env::var("RCLINC_REAL_CLIPBOARD").as_deref() != Ok("1") {
        eprintln!("skipped: RCLINC_REAL_CLIPBOARD is not set to 1");
        return None;
    }
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (sender, reports) = channel();
    let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
        let _ = sender.send(change);
    });
    let options = BackendOptions {
        images: true,
        ..BackendOptions::default()
    };
    let backend = open_well(&options, &on_change);
    println!("backend: {:?}", backend.status());
    assert!(backend.handles_images());
    let clipboard = Clipboard {
        backend,
        reports,
        programs: RefCell::default(),
        _turn: turn,
    };
    if cfg!(target_os = "linux") {
        clipboard.warm_up();
    }
    Some(clipboard)
}

/// On GNOME, the name on the bus may still belong to the backend of the test before.
fn open_well(options: &BackendOptions, on_change: &OnChange) -> Box<dyn ClipboardBackend> {
    let give_up = Instant::now() + PATIENCE;
    loop {
        let backend = open(options, on_change);
        let status = backend.status();
        if status.health == Health::Good {
            // Anything else would mean that the test looks at another clipboard.
            if let Ok(expected) = std::env::var("RCLINC_EXPECTED_BACKEND") {
                assert_eq!(status.name, expected);
            }
            return backend;
        }
        assert!(Instant::now() < give_up, "{status:?}");
    }
}

impl Clipboard {
    /// On GNOME, it takes a moment until the extension knows that images are wanted.
    fn warm_up(&self) {
        let give_up = Instant::now() + PATIENCE;
        let png = picture(255);
        loop {
            self.copy_image(&png, ImageKind::Png, Marking::None, None);
            let report = self.reports.recv_timeout(Duration::from_secs(1));
            if report.is_ok_and(|change| change.image.is_some()) {
                break;
            }
            assert!(Instant::now() < give_up, "{:?}", self.backend.status());
        }
        self.settle();
        self.reports.try_iter().count();
    }

    /// Another program copies a text.
    fn copy(&self, text: &str) {
        let copied = copy(text, Marking::None).unwrap();
        self.programs.borrow_mut().push(copied);
    }

    /// Another program copies an image, together with a text if there is one.
    fn copy_image(&self, png: &ImageData, kind: ImageKind, marking: Marking, text: Option<&str>) {
        let copied = copy_image(png.as_bytes(), kind, marking, text).unwrap();
        self.programs.borrow_mut().push(copied);
    }

    /// Writes an image and waits until others get it.
    fn write(&self, png: &ImageData) {
        let checked = rclinc_image::check(png.as_bytes()).unwrap();
        let image = Image::png(checked.width, checked.height, png.clone());
        self.backend.write_image(&image).unwrap();
        self.settle();
        // On GNOME, that does not say when the extension has done it.
        #[cfg(target_os = "linux")]
        {
            let directory = tempfile::tempdir().unwrap();
            let file = directory.path().join("written.png");
            let give_up = Instant::now() + PATIENCE;
            while !paste(&file) || std::fs::read(&file).unwrap() != png.as_bytes() {
                assert!(Instant::now() < give_up, "{:?}", self.backend.status());
            }
        }
    }

    fn next(&self) -> ClipboardChange {
        let report = self.reports.recv_timeout(PATIENCE);
        report.unwrap_or_else(|_| {
            // Whether it is not there, or is there and nobody has told us.
            #[cfg(target_os = "linux")]
            if !is_plain_wayland() {
                let mut xclip = Command::new("xclip");
                xclip.args(["-selection", "clipboard", "-t", "TARGETS", "-o"]);
                println!("in the clipboard: {:?}", xclip.output());
            }
            panic!("no report; {:?}", self.backend.status())
        })
    }

    /// The next report has to be about an image that could be read.
    fn next_image(&self) -> (Image, Fingerprint) {
        match self.next() {
            ClipboardChange {
                image: Some(CopiedImage::Read { image, fingerprint }),
                sensitivity: Sensitivity::NotSensitive,
                ..
            } => (image, fingerprint),
            other => panic!("{other:?}"),
        }
    }

    /// Copies a text, which has to be the next thing that is reported.
    fn nothing_until(&self, text: &str) {
        self.settle();
        self.copy(text);
        let change = self.next();
        assert_eq!((change.text.as_str(), change.image), (text, None));
    }

    /// Waits until the backend has written and reported everything so far.
    fn settle(&self) {
        let (sender, settled) = channel();
        let done = Box::new(move || sender.send(()).unwrap());
        self.backend.settle(done);
        settled.recv_timeout(PATIENCE).unwrap();
    }
}

/// A picture in which every pixel is different, so that nothing can be mixed up.
fn picture(seed: u8) -> ImageData {
    let png = rclinc_image::encode(61, 43, false, |y, row| {
        for (x, pixel) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            *pixel = [
                x as u8 * 4,
                y as u8 * 5,
                (x as u8 ^ y as u8).wrapping_add(seed),
            ];
        }
        Ok(())
    });
    png.unwrap()
}

fn fingerprint(png: &ImageData) -> Fingerprint {
    rclinc_image::check(png.as_bytes()).unwrap().fingerprint
}

/// Runs a script of the system.
#[cfg(not(target_os = "linux"))]
fn run(program: &str, arguments: &[&str]) -> Vec<u8> {
    let output = Command::new(program).args(arguments).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// PowerShell with the clipboard of .NET.
#[cfg(windows)]
fn powershell(script: &str) {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
         Add-Type -AssemblyName System.Windows.Forms, System.Drawing; {script}"
    );
    run(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Sta", "-Command", &script],
    );
}

/// Whether this is a desktop with Wayland on which X11 programs do not get everything.
#[cfg(target_os = "linux")]
fn is_plain_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("XDG_CURRENT_DESKTOP").as_deref() != Ok("GNOME")
}

/// Another program copies what is in this file.
#[cfg(target_os = "linux")]
fn copy_as(format: &str, file: &Path) {
    let mut command = if is_plain_wayland() {
        let mut command = Command::new("wl-copy");
        command.args(["--type", format]);
        command
    } else {
        let mut command = Command::new("xclip");
        command.args(["-selection", "clipboard", "-t", format, "-i"]);
        command
    };
    // It stays in the background until somebody else copies something, so nobody may wait
    // for the end of its output.
    let status = command
        .stdin(std::fs::File::open(file).unwrap())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    assert!(status.unwrap().success());
}

/// Another program pastes an image into this file, if there is one.
#[cfg(target_os = "linux")]
fn paste(file: &Path) -> bool {
    let mut command = if is_plain_wayland() {
        let mut command = Command::new("wl-paste");
        command.args(["--type", "image/png"]);
        command
    } else {
        let mut command = Command::new("xclip");
        command.args(["-selection", "clipboard", "-t", "image/png", "-o"]);
        command
    };
    command.stdout(std::fs::File::create(file).unwrap());
    command.status().unwrap().success()
}

/// Another program copies the picture in this file.
fn other_program_copies(file: &Path) {
    #[cfg(target_os = "linux")]
    copy_as("image/png", file);
    #[cfg(not(target_os = "linux"))]
    let file = file.display();
    #[cfg(target_os = "macos")]
    run(
        "osascript",
        &[
            "-e",
            &format!("set the clipboard to (read (POSIX file \"{file}\") as «class PNGf»)"),
        ],
    );
    #[cfg(windows)]
    powershell(&format!(
        "[System.Windows.Forms.Clipboard]::SetImage([System.Drawing.Image]::FromFile('{file}'))"
    ));
}

/// Another program copies the file itself.
fn other_program_copies_file(file: &Path) {
    #[cfg(target_os = "linux")]
    {
        let list = file.with_extension("uri-list");
        std::fs::write(&list, format!("file://{}\r\n", file.display())).unwrap();
        copy_as("text/uri-list", &list);
    }
    #[cfg(not(target_os = "linux"))]
    let file = file.display();
    #[cfg(target_os = "macos")]
    run(
        "osascript",
        &[
            "-e",
            &format!("set the clipboard to (POSIX file \"{file}\")"),
        ],
    );
    #[cfg(windows)]
    powershell(&format!("Set-Clipboard -Path '{file}'"));
}

/// Another program pastes the picture into this file.
fn other_program_pastes(file: &Path) {
    #[cfg(target_os = "linux")]
    assert!(paste(file));
    #[cfg(not(target_os = "linux"))]
    let file = file.display();
    #[cfg(target_os = "macos")]
    run(
        "osascript",
        &[
            "-e",
            "set pastedImage to (the clipboard as «class PNGf»)",
            "-e",
            &format!(
                "set imageFile to open for access (POSIX file \"{file}\") with write permission"
            ),
            "-e",
            "write pastedImage to imageFile",
            "-e",
            "close access imageFile",
        ],
    );
    #[cfg(windows)]
    powershell(&format!(
        "[System.Windows.Forms.Clipboard]::GetImage().Save('{file}', \
         [System.Drawing.Imaging.ImageFormat]::Png)"
    ));
}

/// The largest danger: if a device took what it wrote itself for a new copy, two devices would
/// send the same picture back and forth forever.
// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn invariant_s28_our_own_image_is_not_reported_but_that_of_others_is() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let png = picture(1);
    for _ in 0..3 {
        clipboard.write(&png);
        // Long enough for anything that happens a little later.
        let late = clipboard.reports.recv_timeout(Duration::from_secs(2));
        assert_eq!(late, Err(std::sync::mpsc::RecvTimeoutError::Timeout));
    }

    // Now somebody else copies the same picture. It is recognised by what it looks like.
    for kind in [ImageKind::Png, ImageKind::Native] {
        clipboard.copy_image(&png, kind, Marking::None, None);
        let (image, looks) = clipboard.next_image();
        assert_eq!(looks, fingerprint(&png), "{kind:?}");
        assert_eq!((image.info().width, image.info().height), (61, 43));
    }
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("picture.png");
    std::fs::write(&file, png.as_bytes()).unwrap();
    clipboard.write(&png);
    other_program_copies(&file);
    assert_eq!(clipboard.next_image().1, fingerprint(&png), "a program");
    clipboard.nothing_until("RCLINC_TEST_MARKER_after our image");
}

/// Otherwise, the next copy of an older image would be taken for a late report about our own write.
// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn invariant_s28_it_is_known_when_our_own_image_is_there() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    for number in 6..9 {
        let png = picture(number);
        let checked = rclinc_image::check(png.as_bytes()).unwrap();
        let image = Image::png(checked.width, checked.height, png);
        let (sender, told) = channel();
        let written = Box::new(move || sender.send(()).unwrap());
        clipboard.backend.write_image_then(&image, written).unwrap();
        told.recv_timeout(PATIENCE).unwrap();
    }
    clipboard.copy_image(&picture(6), ImageKind::Png, Marking::None, None);
    assert_eq!(clipboard.next_image().1, fingerprint(&picture(6)));
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn images_come_from_other_programs_and_reach_them() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("copied.png");
    let png = picture(2);
    std::fs::write(&file, png.as_bytes()).unwrap();
    other_program_copies(&file);
    assert_eq!(clipboard.next_image().1, fingerprint(&png));

    let ours = picture(3);
    clipboard.write(&ours);
    let file = directory.path().join("pasted.png");
    other_program_pastes(&file);
    let pasted = ImageData::new(std::fs::read(&file).unwrap());
    assert_eq!(fingerprint(&pasted), fingerprint(&ours));
    clipboard.nothing_until("RCLINC_TEST_MARKER_after pasting");
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn a_text_goes_before_an_image_and_files_are_neither() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let png = picture(4);
    for kind in [ImageKind::Png, ImageKind::Native] {
        let text = format!("RCLINC_TEST_MARKER_with a picture {kind:?}");
        clipboard.copy_image(&png, kind, Marking::None, Some(&text));
        let change = clipboard.next();
        assert_eq!((change.text.as_str(), change.image), (text.as_str(), None));
    }
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("file.png");
    std::fs::write(&file, png.as_bytes()).unwrap();
    other_program_copies_file(&file);
    clipboard.nothing_until("RCLINC_TEST_MARKER_after a file");
}

// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn sensitive_and_large_images_are_not_read() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    let png = picture(5);
    for kind in [ImageKind::Png, ImageKind::Native] {
        clipboard.copy_image(&png, kind, Marking::Sensitive, None);
        let change = clipboard.next();
        assert_eq!(change.sensitivity, Sensitivity::Sensitive);
        assert_eq!((change.text.as_str(), change.image), ("", None));
    }
    let large = [png.as_bytes(), &vec![1; MAX_IMAGE_BYTES + 1024 * 1024]].concat();
    let directory = tempfile::tempdir().unwrap();
    if cfg!(target_os = "linux") {
        // In pieces, which our own helper cannot do.
        let file = directory.path().join("large.png");
        std::fs::write(&file, &large).unwrap();
        other_program_copies(&file);
    } else {
        clipboard.copy_image(&ImageData::new(large), ImageKind::Png, Marking::None, None);
    }
    assert_eq!(clipboard.next().image, Some(CopiedImage::TooLarge));

    // Without the option, images are as if they were not there.
    let Clipboard {
        backend,
        programs,
        _turn,
        ..
    } = clipboard;
    drop(backend);
    let (sender, reports) = channel();
    let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
        let _ = sender.send(change);
    });
    let backend = open_well(&BackendOptions::default(), &on_change);
    assert!(!backend.handles_images());
    let clipboard = Clipboard {
        backend,
        reports,
        programs,
        _turn,
    };
    clipboard.copy_image(&png, ImageKind::Native, Marking::None, None);
    clipboard.nothing_until("RCLINC_TEST_MARKER_texts only");
}

/// X11 has a limit for what goes at once, and D-Bus has another one.
// Ignored: needs a graphical session and overwrites the real clipboard.
#[test]
#[ignore = "touches the real clipboard; set RCLINC_REAL_CLIPBOARD=1"]
fn images_of_many_megabytes_arrive_as_they_are() {
    let Some(clipboard) = real_clipboard() else {
        return;
    };
    // Noise does not get smaller, so this is about 14 MB.
    let mut noise = 1_u32;
    let png = rclinc_image::encode(2160, 2160, false, |_, row| {
        for byte in row {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            *byte = noise.to_le_bytes()[0];
        }
        Ok(())
    });
    let png = png.unwrap();
    assert!(png.len() > 12_000_000 && png.len() < MAX_IMAGE_BYTES);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("large.png");
    std::fs::write(&file, png.as_bytes()).unwrap();
    other_program_copies(&file);
    assert_eq!(clipboard.next_image().1, fingerprint(&png));

    clipboard.copy("RCLINC_TEST_MARKER_in between");
    clipboard.next();
    clipboard.write(&png);
    let file = directory.path().join("pasted.png");
    other_program_pastes(&file);
    let pasted = ImageData::new(std::fs::read(&file).unwrap());
    assert_eq!(fingerprint(&pasted), fingerprint(&png));
    clipboard.nothing_until("RCLINC_TEST_MARKER_after a large image");
}
