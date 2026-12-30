//! Checks with images against the clipboard of the machine the tests run on. See
//! `real_clipboard.rs` for the rules; they are the same:
//!
//! ```text
//! RCLINC_REAL_CLIPBOARD=1 cargo test -p rclinc-clipboard --test real_images -- --ignored
//! ```
//!
//! The other programs are the scripting languages that every system has.
#![cfg(any(target_os = "macos", windows))]
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, channel},
    },
    time::Duration,
};

use rclinc_clipboard::{
    BackendOptions, ClipboardBackend, ClipboardChange, CopiedImage, Health, OnChange, open,
    testing::{ImageKind, Marking, copy, copy_image},
};
use rclinc_core::{Image, ImageData, MAX_IMAGE_BYTES, Sensitivity};
use rclinc_image::Fingerprint;

const PATIENCE: Duration = Duration::from_secs(20);

struct Clipboard {
    backend: Box<dyn ClipboardBackend>,
    reports: Receiver<ClipboardChange>,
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
    let backend = open(&options, &on_change);
    assert_eq!(backend.status().health, Health::Good);
    assert!(backend.handles_images());
    Some(Clipboard {
        backend,
        reports,
        _turn: turn,
    })
}

impl Clipboard {
    fn next(&self) -> ClipboardChange {
        let report = self.reports.recv_timeout(PATIENCE);
        report.unwrap_or_else(|_| panic!("no report; {:?}", self.backend.status()))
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
        let _copied = copy(text, Marking::None).unwrap();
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

fn write(clipboard: &Clipboard, png: &ImageData) {
    let image = Image::png(61, 43, png.clone());
    clipboard.backend.write_image(&image).unwrap();
}

/// Runs a script of the system.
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

/// Another program copies the picture in this file.
fn other_program_copies(file: &Path) {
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
        write(&clipboard, &png);
        // Long enough for anything that happens a little later.
        clipboard.settle();
        let late = clipboard.reports.recv_timeout(Duration::from_secs(2));
        assert_eq!(late, Err(std::sync::mpsc::RecvTimeoutError::Timeout));
    }

    // Now somebody else copies the same picture. It is recognised by what it looks like.
    for kind in [ImageKind::Png, ImageKind::Native] {
        copy_image(png.as_bytes(), kind, Marking::None, None).unwrap();
        let (image, looks) = clipboard.next_image();
        assert_eq!(looks, fingerprint(&png), "{kind:?}");
        assert_eq!((image.info().width, image.info().height), (61, 43));
    }
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("picture.png");
    std::fs::write(&file, png.as_bytes()).unwrap();
    write(&clipboard, &png);
    clipboard.settle();
    other_program_copies(&file);
    assert_eq!(clipboard.next_image().1, fingerprint(&png), "a program");
    clipboard.nothing_until("RCLINC_TEST_MARKER_after our image");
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
    write(&clipboard, &ours);
    clipboard.settle();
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
        copy_image(png.as_bytes(), kind, Marking::None, Some(&text)).unwrap();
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
        copy_image(png.as_bytes(), kind, Marking::Sensitive, None).unwrap();
        let change = clipboard.next();
        assert_eq!(change.sensitivity, Sensitivity::Sensitive);
        assert_eq!((change.text.as_str(), change.image), ("", None));
    }
    let large = [png.as_bytes(), &vec![1; MAX_IMAGE_BYTES + 1024 * 1024]].concat();
    copy_image(&large, ImageKind::Png, Marking::None, None).unwrap();
    assert_eq!(clipboard.next().image, Some(CopiedImage::TooLarge));

    // Without the option, images are as if they were not there.
    let Clipboard { backend, _turn, .. } = clipboard;
    drop(backend);
    let (sender, reports) = channel();
    let on_change: OnChange = Arc::new(move |change: ClipboardChange| {
        let _ = sender.send(change);
    });
    let backend = open(&BackendOptions::default(), &on_change);
    assert!(!backend.handles_images());
    let clipboard = Clipboard {
        backend,
        reports,
        _turn,
    };
    copy_image(png.as_bytes(), ImageKind::Native, Marking::None, None).unwrap();
    clipboard.nothing_until("RCLINC_TEST_MARKER_texts only");
}
