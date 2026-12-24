//! User settings from `config.toml`.

use rclinc_clipboard::{BackendKind, BackendOptions};
use serde::Deserialize;

/// All settings. Everything has a default, unknown names are errors.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[clipboard]`
    pub clipboard: ClipboardConfig,
    /// `[windows]`
    pub windows: WindowsConfig,
}

/// Settings of the local clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    /// Which backend to use; chosen by platform and desktop if absent.
    pub backend: BackendChoice,
}

/// Selection of a clipboard backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "BackendName")]
pub struct BackendChoice(pub Option<BackendKind>);

/// How the choice is written in the file.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BackendName {
    Auto,
    None,
    X11,
    DataControl,
    Gnome,
    Windows,
    Macos,
}

impl From<BackendName> for BackendChoice {
    fn from(name: BackendName) -> Self {
        Self(match name {
            BackendName::Auto => None,
            BackendName::None => Some(BackendKind::None),
            BackendName::X11 => Some(BackendKind::X11),
            BackendName::DataControl => Some(BackendKind::DataControl),
            BackendName::Gnome => Some(BackendKind::Gnome),
            BackendName::Windows => Some(BackendKind::Windows),
            BackendName::Macos => Some(BackendKind::Macos),
        })
    }
}

/// Settings that only matter on Windows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowsConfig {
    /// Keep texts from other devices out of the Windows clipboard history.
    pub exclude_from_history: bool,
}

impl Config {
    /// Parses the content of a configuration file.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// The part that concerns the clipboard backend.
    pub fn backend_options(&self) -> BackendOptions {
        BackendOptions {
            kind: self.clipboard.backend.0,
            exclude_from_windows_history: self.windows.exclude_from_history,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_means_defaults() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn clipboard_settings_reach_the_backend() {
        let options = |text: &str| Config::parse(text).unwrap().backend_options();
        assert_eq!(options("[clipboard]\nbackend = \"auto\""), options(""));
        assert_eq!(options("").kind, None);
        assert!(!options("").exclude_from_windows_history);
        for (name, kind) in [
            ("none", BackendKind::None),
            ("x11", BackendKind::X11),
            ("data-control", BackendKind::DataControl),
            ("gnome", BackendKind::Gnome),
            ("windows", BackendKind::Windows),
            ("macos", BackendKind::Macos),
        ] {
            let text = format!("[clipboard]\nbackend = \"{name}\"");
            assert_eq!(options(&text).kind, Some(kind));
        }
        assert!(options("[windows]\nexclude_from_history = true").exclude_from_windows_history);
    }

    #[test]
    fn mistakes_are_reported() {
        for mistake in [
            "[clipbord]",
            "[clipboard]\nbackend = \"x12\"",
            "[windows]\nx = 1",
        ] {
            assert!(Config::parse(mistake).is_err(), "{mistake}");
        }
    }
}
