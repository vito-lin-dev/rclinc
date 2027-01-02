//! The part of `config.toml` that the interface shows and changes.

use std::fmt;

use rclinc_core::Direction;
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, Table, value};

use crate::text::Language;

/// What the settings page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The language, if it should not be that of the system.
    pub language: Option<Language>,
    /// Whether recent copies are only shown on request.
    pub hide_previews: bool,
    /// Whether to tell about new and removed devices.
    pub notify: bool,
    /// Whether images are shared as well.
    pub images: bool,
    /// Which way copies travel.
    pub direction: Direction,
    /// Whether no public servers are used.
    pub local_only: bool,
    /// Whether to look for new versions once a day.
    pub check_updates: bool,
    /// Whether a phone stays connected while the app is not in front (D88).
    pub keep_connected: bool,
    /// Whether opening the app on a phone sends what is in the clipboard.
    pub send_on_open: bool,
    /// Whether a phone also gets images at once where the traffic may cost money.
    pub fetch_on_metered: bool,
    /// What a phone does with images that are larger than rclinc shares.
    pub large_images: LargeImages,
}

/// See [`Settings::large_images`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LargeImages {
    /// The user is asked each time.
    #[default]
    Ask,
    /// A smaller copy is sent.
    Shrink,
    /// Nothing is sent.
    Refuse,
}

impl LargeImages {
    /// How it is written in the file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Shrink => "shrink",
            Self::Refuse => "refuse",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            hide_previews: false,
            notify: true,
            images: true,
            direction: Direction::Both,
            local_only: false,
            check_updates: true,
            keep_connected: false,
            send_on_open: false,
            fetch_on_metered: false,
            large_images: LargeImages::Ask,
        }
    }
}

/// A setting with its new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    /// See [`Settings::language`].
    Language(Option<Language>),
    /// See [`Settings::hide_previews`].
    HidePreviews(bool),
    /// See [`Settings::notify`].
    Notify(bool),
    /// See [`Settings::images`].
    Images(bool),
    /// See [`Settings::direction`].
    Direction(Direction),
    /// See [`Settings::local_only`].
    LocalOnly(bool),
    /// See [`Settings::check_updates`].
    CheckUpdates(bool),
    /// See [`Settings::keep_connected`].
    KeepConnected(bool),
    /// See [`Settings::send_on_open`].
    SendOnOpen(bool),
    /// See [`Settings::fetch_on_metered`].
    FetchOnMetered(bool),
    /// See [`Settings::large_images`].
    LargeImages(LargeImages),
}

impl Change {
    /// Whether the background service only notices it when it starts.
    pub fn needs_restart(self) -> bool {
        match self {
            Self::Language(_)
            | Self::HidePreviews(_)
            | Self::CheckUpdates(_)
            | Self::KeepConnected(_)
            | Self::SendOnOpen(_)
            | Self::FetchOnMetered(_)
            | Self::LargeImages(_) => false,
            Self::Notify(_) | Self::Images(_) | Self::Direction(_) | Self::LocalOnly(_) => true,
        }
    }
}

/// `config.toml` has a mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError(String);

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SettingsError {}

fn parse(text: &str) -> Result<DocumentMut, SettingsError> {
    text.parse().map_err(|error: toml_edit::TomlError| {
        // The rest of the message quotes the file.
        SettingsError(format!("config.toml: {}", error.message()))
    })
}

/// The part of the document that is called `name`, created if necessary.
fn section<'a>(
    document: &'a mut DocumentMut,
    name: &str,
) -> Result<&'a mut dyn toml_edit::TableLike, SettingsError> {
    let section = document
        .entry(name)
        .or_insert_with(|| Item::Table(Table::new()));
    let problem = SettingsError(format!("config.toml: `{name}` is not a table"));
    section.as_table_like_mut().ok_or(problem)
}

impl Settings {
    /// Reads the text of `config.toml`. Leaves everything it does not know to the background
    /// service, which checks the whole file.
    pub fn read(text: &str) -> Result<Self, SettingsError> {
        let document = parse(text)?;
        let find = |section, key| document.get(section).and_then(|table| table.get(key));
        let switch = |section, key, default| match find(section, key) {
            None => Ok(default),
            Some(item) => item.as_bool().ok_or_else(|| {
                SettingsError(format!(
                    "config.toml: `{section}.{key}` is not true or false"
                ))
            }),
        };
        let word = |section, key| find(section, key).and_then(Item::as_str);
        Ok(Self {
            language: word("gui", "language").and_then(Language::from_code),
            hide_previews: switch("gui", "hide_previews", false)?,
            notify: switch("notify", "enabled", true)?,
            images: switch("sync", "images", true)?,
            direction: match word("sync", "direction") {
                Some("send-only") => Direction::SendOnly,
                Some("receive-only") => Direction::ReceiveOnly,
                _ => Direction::Both,
            },
            local_only: !switch("discovery", "dns", true)?
                && word("relay", "mode") == Some("disabled"),
            check_updates: switch("gui", "check_updates", true)?,
            keep_connected: switch("mobile", "keep_connected", false)?,
            send_on_open: switch("mobile", "send_on_open", false)?,
            fetch_on_metered: switch("mobile", "fetch_on_metered", false)?,
            large_images: match word("mobile", "large_images") {
                Some("shrink") => LargeImages::Shrink,
                Some("refuse") => LargeImages::Refuse,
                _ => LargeImages::Ask,
            },
        })
    }

    /// Changes one setting in the text of `config.toml` and leaves the rest as it is,
    /// including comments.
    pub fn change(text: &str, change: Change) -> Result<String, SettingsError> {
        let mut document = parse(text)?;
        match change {
            Change::Language(Some(language)) => {
                section(&mut document, "gui")?.insert("language", value(language.code()));
            }
            Change::Language(None) => {
                section(&mut document, "gui")?.remove("language");
            }
            Change::HidePreviews(on) => {
                section(&mut document, "gui")?.insert("hide_previews", value(on));
            }
            // The background service of 0.1.0 does not start if it finds this name, so it is
            // only there for those who have changed it.
            Change::CheckUpdates(false) => {
                section(&mut document, "gui")?.insert("check_updates", value(false));
            }
            Change::CheckUpdates(true) => {
                section(&mut document, "gui")?.remove("check_updates");
            }
            Change::KeepConnected(on) => {
                section(&mut document, "mobile")?.insert("keep_connected", value(on));
            }
            Change::SendOnOpen(on) => {
                section(&mut document, "mobile")?.insert("send_on_open", value(on));
            }
            Change::FetchOnMetered(on) => {
                section(&mut document, "mobile")?.insert("fetch_on_metered", value(on));
            }
            Change::LargeImages(what) => {
                section(&mut document, "mobile")?.insert("large_images", value(what.name()));
            }
            Change::Notify(on) => {
                section(&mut document, "notify")?.insert("enabled", value(on));
            }
            // The same as for updates: no version before 0.2.0 knows this name.
            Change::Images(false) => {
                section(&mut document, "sync")?.insert("images", value(false));
            }
            Change::Images(true) => {
                section(&mut document, "sync")?.remove("images");
            }
            Change::Direction(direction) => {
                let word = match direction {
                    Direction::Both => "both",
                    Direction::SendOnly => "send-only",
                    Direction::ReceiveOnly => "receive-only",
                };
                section(&mut document, "sync")?.insert("direction", value(word));
            }
            Change::LocalOnly(on) => {
                section(&mut document, "discovery")?.insert("dns", value(!on));
                // Whoever has listed relays of their own wants those back. Meanwhile, they are
                // elsewhere, because the background service refuses a list that is not used.
                let places = [("relay", "urls"), ("gui", "own_relays")];
                let [from, to] = if on { places } else { [places[1], places[0]] };
                let list = section(&mut document, from.0)?.remove(from.1);
                let has_list = list
                    .as_ref()
                    .and_then(Item::as_array)
                    .is_some_and(|urls| !urls.is_empty());
                if let Some(list) = list.filter(|_| has_list) {
                    section(&mut document, to.0)?.insert(to.1, list);
                }
                let mode = match (on, has_list) {
                    (true, _) => "disabled",
                    (false, true) => "custom",
                    (false, false) => "default",
                };
                section(&mut document, "relay")?.insert("mode", value(mode));
            }
        }
        Ok(document.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_means_the_defaults() {
        assert_eq!(Settings::read("").unwrap(), Settings::default());
    }

    #[test]
    fn every_change_can_be_read_again() {
        let mut text = "# mine\n[discovery]\nmdns = false # keep\n".to_owned();
        for change in [
            Change::Language(Some(Language::Chinese)),
            Change::HidePreviews(true),
            Change::Notify(false),
            Change::Images(false),
            Change::Direction(Direction::SendOnly),
            Change::LocalOnly(true),
            Change::CheckUpdates(false),
            Change::KeepConnected(true),
            Change::SendOnOpen(true),
            Change::FetchOnMetered(true),
            Change::LargeImages(LargeImages::Shrink),
        ] {
            text = Settings::change(&text, change).unwrap();
        }
        let expected = Settings {
            language: Some(Language::Chinese),
            hide_previews: true,
            notify: false,
            images: false,
            direction: Direction::SendOnly,
            local_only: true,
            check_updates: false,
            keep_connected: true,
            send_on_open: true,
            fetch_on_metered: true,
            large_images: LargeImages::Shrink,
        };
        assert_eq!(Settings::read(&text).unwrap(), expected);
        assert!(text.starts_with("# mine\n[discovery]\nmdns = false # keep\n"));
        for change in [
            Change::Language(None),
            Change::HidePreviews(false),
            Change::Notify(true),
            Change::Images(true),
            Change::Direction(Direction::Both),
            Change::LocalOnly(false),
            Change::CheckUpdates(true),
            Change::KeepConnected(false),
            Change::SendOnOpen(false),
            Change::FetchOnMetered(false),
            Change::LargeImages(LargeImages::Ask),
        ] {
            text = Settings::change(&text, change).unwrap();
        }
        assert_eq!(Settings::read(&text).unwrap(), Settings::default());
        assert!(text.contains("mdns = false # keep"));
    }

    /// 0.1.0 refuses a file with a name that it does not know.
    #[test]
    fn looking_for_updates_leaves_no_trace_if_it_is_as_usual() {
        let text = "[gui]\nlanguage = \"en\" # mine\n";
        let off = Settings::change(text, Change::CheckUpdates(false)).unwrap();
        assert_eq!(off, text.to_owned() + "check_updates = false\n");
        assert_eq!(
            Settings::change(&off, Change::CheckUpdates(true)).unwrap(),
            text
        );
        assert_eq!(
            Settings::change(text, Change::CheckUpdates(true)).unwrap(),
            text
        );
        let written = Settings::read("[gui]\ncheck_updates = true").unwrap();
        assert!(written.check_updates);
    }

    /// Neither does any version before 0.2.0 know this one.
    #[test]
    fn sharing_images_leaves_no_trace_if_it_is_as_usual() {
        let text = "[sync]\ndirection = \"send-only\" # mine\n";
        let off = Settings::change(text, Change::Images(false)).unwrap();
        assert_eq!(off, text.to_owned() + "images = false\n");
        for before in [&off, text] {
            let on = Settings::change(before, Change::Images(true)).unwrap();
            assert_eq!(on, text);
        }
    }

    #[test]
    fn own_relays_come_back() {
        let text = "[relay]\nmode = \"custom\"\nurls = [\"https://relay.example\"]\n";
        let off = Settings::change(text, Change::LocalOnly(true)).unwrap();
        assert!(off.contains("disabled") && off.contains("https://relay.example"));
        let on = Settings::change(&off, Change::LocalOnly(false)).unwrap();
        assert_eq!(on, text.to_owned() + "\n[discovery]\ndns = true\n\n[gui]\n");
    }

    #[test]
    fn half_of_it_is_not_the_local_network_only() {
        let settings = Settings::read("[relay]\nmode = \"disabled\"").unwrap();
        assert!(!settings.local_only);
    }

    #[test]
    fn mistakes_are_reported_without_quoting_the_file() {
        for text in [
            "secret = ",
            "[gui]\nhide_previews = \"secret\"",
            "gui = \"secret\"",
        ] {
            let error = match Settings::read(text) {
                Err(error) => error,
                Ok(_) => Settings::change(text, Change::HidePreviews(true)).unwrap_err(),
            };
            assert!(!error.to_string().contains("secret"), "{error}");
        }
    }
}
