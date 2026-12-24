//! User settings from `config.toml`.

use serde::Deserialize;

/// All settings. Everything has a default, unknown names are errors.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[clipboard]`
    pub clipboard: ClipboardConfig,
}

/// Settings of the local clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    /// Which backend to use.
    pub backend: BackendChoice,
}

/// Selection of a clipboard backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackendChoice {
    /// Choose by platform and desktop.
    #[default]
    Auto,
    /// Do not touch any clipboard.
    None,
}

impl Config {
    /// Parses the content of a configuration file.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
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
    fn settings_are_read_and_mistakes_are_reported() {
        let config = Config::parse("[clipboard]\nbackend = \"none\"").unwrap();
        assert_eq!(config.clipboard.backend, BackendChoice::None);
        for mistake in ["[clipbord]", "[clipboard]\nbackend = \"x12\""] {
            assert!(Config::parse(mistake).is_err(), "{mistake}");
        }
    }
}
