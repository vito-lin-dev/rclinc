//! Chooses and opens a backend.

use crate::{BackendStatus, ClipboardBackend, Done, Health, NoClipboard, OnChange, WriteError};
use rclinc_core::{ClipText, Image};

/// The available kinds of backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    /// No clipboard at all.
    None,
    /// X11, also reached through XWayland.
    X11,
    /// The Wayland data-control protocols.
    DataControl,
    /// The GNOME Shell extension.
    Gnome,
    /// The Windows clipboard.
    Windows,
    /// The macOS general pasteboard.
    Macos,
}

/// Settings of the backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackendOptions {
    /// Use exactly this backend instead of choosing one.
    pub kind: Option<BackendKind>,
    /// Keep written texts out of the Windows clipboard history.
    pub exclude_from_windows_history: bool,
    /// Read and write images as well, where that is possible.
    pub images: bool,
}

/// Opens the backend to use on this machine.
///
/// Never fails: if the preferred backend does not work, the next best one is
/// used and its status says so. With nothing left there is no clipboard, but
/// the daemon still runs.
pub fn open(options: &BackendOptions, on_change: &OnChange) -> Box<dyn ClipboardBackend> {
    let candidates = match options.kind {
        Some(kind) => vec![kind],
        None => preferred(),
    };
    open_first(&candidates, |kind| open_one(kind, options, on_change))
}

fn open_first(
    candidates: &[BackendKind],
    open: impl Fn(BackendKind) -> Result<Box<dyn ClipboardBackend>, String>,
) -> Box<dyn ClipboardBackend> {
    let mut problems = Vec::new();
    for &kind in candidates {
        match open(kind) {
            Ok(backend) if problems.is_empty() => return backend,
            Ok(backend) => {
                return Box::new(Fallback {
                    backend,
                    reason: problems.join("; "),
                });
            }
            Err(problem) => problems.push(problem),
        }
    }
    Box::new(Fallback {
        backend: Box::new(NoClipboard),
        reason: problems.join("; "),
    })
}

/// A working backend that was not the first choice.
struct Fallback {
    backend: Box<dyn ClipboardBackend>,
    reason: String,
}

impl ClipboardBackend for Fallback {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        self.backend.write(text)
    }

    fn handles_images(&self) -> bool {
        self.backend.handles_images()
    }

    fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
        self.backend.write_image_then(image, written)
    }

    fn settle(&self, done: Done) {
        self.backend.settle(done);
    }

    fn status(&self) -> BackendStatus {
        let BackendStatus {
            name,
            health,
            extension,
        } = self.backend.status();
        let reason = match health {
            Health::Good => self.reason.clone(),
            Health::Degraded(reason) => format!("{}; {reason}", self.reason),
        };
        BackendStatus {
            name,
            health: Health::Degraded(reason),
            extension,
        }
    }
}

#[cfg(target_os = "linux")]
fn preferred() -> Vec<BackendKind> {
    linux_candidates(|name| std::env::var(name).ok())
}

#[cfg(target_os = "macos")]
fn preferred() -> Vec<BackendKind> {
    vec![BackendKind::Macos]
}

#[cfg(windows)]
fn preferred() -> Vec<BackendKind> {
    vec![BackendKind::Windows]
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn preferred() -> Vec<BackendKind> {
    vec![BackendKind::None]
}

#[allow(unused_variables)] // which parameters matter depends on the platform
fn open_one(
    kind: BackendKind,
    options: &BackendOptions,
    on_change: &OnChange,
) -> Result<Box<dyn ClipboardBackend>, String> {
    match kind {
        BackendKind::None => Ok(Box::new(NoClipboard)),
        #[cfg(target_os = "linux")]
        BackendKind::X11 => crate::linux::x11::open(on_change.clone(), options.images),
        #[cfg(target_os = "linux")]
        BackendKind::DataControl => {
            crate::linux::data_control::open(on_change.clone(), options.images)
        }
        #[cfg(target_os = "linux")]
        BackendKind::Gnome => crate::gnome::open(on_change.clone(), options.images),
        #[cfg(target_os = "macos")]
        BackendKind::Macos => crate::macos::open(on_change.clone(), options.images),
        #[cfg(windows)]
        BackendKind::Windows => crate::windows::open(on_change.clone(), options),
        kind => Err(format!("the {kind:?} backend is not available here")),
    }
}

/// Whether the clipboard needs the extension of GNOME Shell.
pub(crate) fn is_gnome_on_wayland() -> bool {
    let candidates = linux_candidates(|name| std::env::var(name).ok());
    candidates.contains(&BackendKind::Gnome)
}

/// Order in which to try the Linux backends, given the environment variables
/// of the session. Independent of the platform it runs on, for the tests.
fn linux_candidates(variable: impl Fn(&str) -> Option<String>) -> Vec<BackendKind> {
    let is_set = |name| variable(name).is_some_and(|value| !value.is_empty());
    let is_wayland = is_set("WAYLAND_DISPLAY")
        || variable("XDG_SESSION_TYPE").is_some_and(|kind| kind == "wayland");
    // A list such as "ubuntu:GNOME".
    let is_gnome = variable("XDG_CURRENT_DESKTOP").is_some_and(|desktops| {
        let mut desktops = desktops.split(':');
        desktops.any(|desktop| desktop.eq_ignore_ascii_case("GNOME"))
    });
    if is_wayland && is_gnome {
        vec![BackendKind::Gnome, BackendKind::X11]
    } else if is_wayland {
        vec![BackendKind::DataControl, BackendKind::X11]
    } else if is_set("DISPLAY") {
        vec![BackendKind::X11]
    } else {
        vec![BackendKind::None]
    }
}

#[cfg(test)]
mod tests {
    use rclinc_core::{ImageData, Sensitivity};

    use super::*;
    use crate::{ClipboardChange, CopiedImage};

    fn candidates(variables: &[(&str, &str)]) -> Vec<BackendKind> {
        linux_candidates(|name| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn gnome_on_wayland_uses_the_extension() {
        for desktop in ["GNOME", "ubuntu:GNOME", "gnome"] {
            let found = candidates(&[
                ("XDG_SESSION_TYPE", "wayland"),
                ("XDG_CURRENT_DESKTOP", desktop),
                ("DISPLAY", ":0"),
            ]);
            assert_eq!(found, [BackendKind::Gnome, BackendKind::X11], "{desktop}");
        }
    }

    #[test]
    fn other_wayland_desktops_use_data_control() {
        let expected = [BackendKind::DataControl, BackendKind::X11];
        let kde = [
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("XDG_CURRENT_DESKTOP", "KDE"),
        ];
        assert_eq!(candidates(&kde), expected);
        assert_eq!(candidates(&[("WAYLAND_DISPLAY", "wayland-1")]), expected);
    }

    #[test]
    fn x11_sessions_use_x11_even_on_gnome() {
        let found = candidates(&[
            ("DISPLAY", ":0"),
            ("XDG_SESSION_TYPE", "x11"),
            ("XDG_CURRENT_DESKTOP", "GNOME"),
        ]);
        assert_eq!(found, [BackendKind::X11]);
    }

    #[test]
    fn without_a_display_there_is_no_clipboard() {
        assert_eq!(candidates(&[]), [BackendKind::None]);
        let tty = [("XDG_SESSION_TYPE", "tty"), ("DISPLAY", "")];
        assert_eq!(candidates(&tty), [BackendKind::None]);
    }

    /// Opens everything but the listed kinds, without touching a clipboard.
    fn open_without(broken: &[BackendKind], candidates: &[BackendKind]) -> BackendStatus {
        let backend = open_first(candidates, |kind| {
            if broken.contains(&kind) {
                Err(format!("{kind:?} is broken"))
            } else {
                Ok(Box::new(NoClipboard))
            }
        });
        backend.status()
    }

    /// A copy nobody was told about yet must not come to light after a pause, also if
    /// the backend is only the second choice.
    #[test]
    fn invariant_s17_a_fallback_settles_the_backend_behind_it() {
        let clipboard = crate::MockClipboard::new();
        let (sender, reports) = std::sync::mpsc::channel();
        let on_change: OnChange = std::sync::Arc::new(move |change: ClipboardChange| {
            let _ = sender.send(change.text.as_str().to_owned());
        });
        let backend = open_first(&[BackendKind::Gnome, BackendKind::X11], |kind| match kind {
            BackendKind::Gnome => Err("no extension".to_owned()),
            _ => Ok(clipboard.backend(on_change.clone())),
        });
        assert!(backend.handles_images());
        let image = CopiedImage::from_png(ImageData::new(Vec::new()));
        assert_eq!(image, None, "not a file at all");
        let png = rclinc_image::encode(2, 1, false, |_, _| Ok(())).unwrap();
        backend.write_image(&Image::png(2, 1, png)).unwrap();
        assert_eq!(clipboard.image_writes().len(), 1);
        reports.try_iter().count();

        clipboard.copy_unnoticed("private", Sensitivity::NotSensitive);
        let (done, settled) = std::sync::mpsc::channel();
        backend.settle(Box::new(move || done.send(()).unwrap()));
        settled.try_recv().unwrap();
        assert_eq!(reports.try_iter().collect::<Vec<_>>(), ["private"]);
    }

    #[test]
    fn a_fallback_is_reported_as_degraded() {
        let candidates = [BackendKind::Gnome, BackendKind::X11];
        assert_eq!(open_without(&[], &candidates).health, Health::Good);
        assert_eq!(
            open_without(&[BackendKind::Gnome], &candidates).health,
            Health::Degraded("Gnome is broken".to_owned())
        );
        assert_eq!(
            open_without(&candidates, &candidates).health,
            Health::Degraded("Gnome is broken; X11 is broken".to_owned())
        );
    }
}
