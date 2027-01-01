//! What the operating system knows about this computer and does for this program.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

use anyhow::Context;
use notify_rust::Notification;
use rclinc_clipboard::{extension, service::is_build_output};
use rclinc_ui_model::{Language, Platform, Surroundings};
use rclinc_update::DOWNLOADS;

use crate::driver::{knows_closing, updates};

/// The option that starts the interface without its window.
pub(crate) const IN_BACKGROUND: &str = "--background";

/// The name of this app where others can see it. The same as in `tauri.conf.json`.
const IDENTIFIER: &str = "io.github.vito-lin-dev.rclinc";

const PLATFORM: Platform = if cfg!(target_os = "macos") {
    Platform::Mac
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Linux
};

/// Where this program is. Linux gives another answer once an update has replaced it, so only
/// the first one counts.
fn own_program() -> io::Result<PathBuf> {
    static FIRST: OnceLock<PathBuf> = OnceLock::new();
    if let Some(program) = FIRST.get() {
        return Ok(program.clone());
    }
    env::current_exe().map(|program| FIRST.get_or_init(|| program).clone())
}

/// The `rclinc` that belongs to this app. The installers put it next to the main program.
pub(crate) fn program() -> anyhow::Result<PathBuf> {
    let own = own_program().context("cannot find this program")?;
    Ok(own.with_file_name(format!("rclinc{}", env::consts::EXE_SUFFIX)))
}

/// The name that people see. A Linux system may only have one for the network.
fn computer() -> String {
    let name = whoami::devicename().or_else(|_| whoami::hostname());
    name.unwrap_or_default()
}

/// The language of the system.
pub(crate) fn language() -> Language {
    Language::of_system(&sys_locale::get_locale().unwrap_or_default())
}

/// What the model has to know about this computer. `directory` is that of the interface.
pub(crate) fn surroundings(
    data_dir: &Path,
    program: &Path,
    directory: &Path,
    is_open: bool,
) -> Surroundings {
    let is_app_image = env::var_os("APPIMAGE").is_some();
    Surroundings {
        platform: PLATFORM,
        language: language(),
        computer: computer(),
        version: rclinc_client::VERSION.to_owned(),
        program: Some(program.display().to_string()),
        lasting: !is_app_image && is_lasting(program),
        in_image: PLATFORM == Platform::Mac && is_in_image(program),
        needs_extension: extension::is_needed(),
        is_open,
        knows_closing: knows_closing(directory),
        updates: updates(directory),
        // Either would be there after the first start of the background service.
        is_new: !["identity.key", "state"]
            .map(|file| data_dir.join(file).exists())
            .contains(&true),
    }
}

/// Whether a program will still be at this place after the next login.
fn is_lasting(program: &Path) -> bool {
    !is_in_image(program) && !is_build_output(program)
}

/// Whether this is a disk image that was opened, or the place from which macOS runs an app
/// that nobody has moved since it was downloaded.
fn is_in_image(program: &Path) -> bool {
    let mut parts = program.components();
    program.starts_with("/Volumes") || parts.any(|part| part.as_os_str() == "AppTranslocation")
}

/// Opens this program at login, without its window, or not any more.
pub fn open_at_login(on: bool) -> Result<(), String> {
    let program = own_program().map_err(|error| error.to_string())?;
    let mut launch = auto_launch::AutoLaunchBuilder::new();
    launch
        .set_app_name(IDENTIFIER)
        .set_app_path(&program.to_string_lossy())
        .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
        // Without this, it would try to change the start of everybody first.
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .set_args(&[IN_BACKGROUND]);
    let launch = launch.build().map_err(|error| error.to_string())?;
    let result = match on {
        true => launch.enable(),
        // Some systems complain if there is nothing to remove.
        false if !launch.is_enabled().unwrap_or(true) => Ok(()),
        false => launch.disable(),
    };
    result.map_err(|error| error.to_string())
}

/// What shows the download page in the default browser, which is only ever sent there (S24).
/// Without the plugin for Tauri, which
/// would also let the page open addresses (S22).
fn browser() -> Command {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/open");
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        /// Otherwise, a black window appears for a moment.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = Command::new("cmd.exe");
        // The first argument in quotation marks would be the title of a window.
        command.creation_flags(CREATE_NO_WINDOW);
        command.raw_arg("/d /c start \"\"");
        command
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut command = Command::new("xdg-open");
    command.arg(DOWNLOADS).stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Shows the download page in the default browser, and returns why that was not possible.
pub(crate) fn open_downloads() -> Result<(), String> {
    match browser().status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.to_string()),
        Err(error) => Err(error.to_string()),
    }
}

/// Shows a notification. Returns why it could not, as far as the system says so.
pub(crate) fn notify(title: &str, body: &str) -> Result<(), String> {
    let mut notification = Notification::new();
    notification.appname("rclinc").summary(title);
    #[cfg(target_os = "macos")]
    // Fails if it was done before, which is fine.
    let _ = notify_rust::set_application(IDENTIFIER);
    #[cfg(windows)]
    // Windows only knows the names of installed programs.
    if program().is_ok_and(|program| !is_build_output(&program)) {
        notification.app_id(IDENTIFIER);
    }
    #[cfg(target_os = "linux")]
    let body = {
        // Some desktops understand markup in the text, and only those want it escaped.
        let abilities = notify_rust::get_capabilities().map_err(|error| error.to_string())?;
        match abilities.iter().any(|ability| ability == "body-markup") {
            true => &without_markup(body),
            false => body,
        }
    };
    notification.body(body);
    notification
        .show()
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(any(target_os = "linux", test))]
fn without_markup(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_app_is_the_same_everywhere() {
        let config = include_str!("../tauri.conf.json");
        assert!(config.contains(&format!("\"identifier\": \"{IDENTIFIER}\"")));
    }

    /// Looks only at the command, so no browser opens during a test.
    #[test]
    fn invariant_s24_the_browser_only_gets_a_fixed_address() {
        let command = browser();
        let arguments = command.get_args();
        let arguments: Vec<_> = arguments.map(|part| part.to_string_lossy()).collect();
        assert_eq!(arguments.last().unwrap(), DOWNLOADS);
        // Nothing in it means anything to the shell of Windows.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "-./:".contains(c);
        assert!(DOWNLOADS.chars().all(is_plain));
    }

    #[test]
    fn places_that_vanish_are_recognised() {
        for (program, lasting, in_image) in [
            (
                "/Applications/rclinc.app/Contents/MacOS/rclinc",
                true,
                false,
            ),
            ("/usr/bin/rclinc", true, false),
            (
                "/Volumes/rclinc/rclinc.app/Contents/MacOS/rclinc",
                false,
                true,
            ),
            (
                "/private/var/folders/a/T/AppTranslocation/B/d/rclinc.app/Contents/MacOS/rclinc",
                false,
                true,
            ),
            ("/home/someone/rclinc/target/release/rclinc", false, false),
        ] {
            let program = Path::new(program);
            assert_eq!(is_lasting(program), lasting, "{program:?}");
            assert_eq!(is_in_image(program), in_image, "{program:?}");
            // Only macOS has these places, and the note only makes sense there.
            let own = tempfile::tempdir().unwrap();
            let around = surroundings(own.path(), program, own.path(), true);
            assert_eq!(around.in_image, in_image && cfg!(target_os = "macos"));
        }
    }

    #[test]
    fn the_computer_is_known() {
        let directory = tempfile::tempdir().unwrap();
        let own = directory.path();
        let read = || surroundings(own, Path::new("/usr/bin/rclinc"), own, true);
        assert!(!read().knows_closing);
        std::fs::write(own.join("knows-closing"), "").unwrap();
        assert!(!read().computer.is_empty());
        assert!(read().knows_closing && read().is_new);
        std::fs::write(directory.path().join("state"), "").unwrap();
        assert!(!read().is_new);
    }

    #[test]
    fn invariant_s19_notifications_have_no_markup() {
        let expected = "&lt;b&gt;a&lt;/b&gt; &amp;amp;";
        assert_eq!(without_markup("<b>a</b> &amp;"), expected);
    }
}
