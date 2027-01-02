//! The language of texts that are not part of a page.

use std::{fs, path::PathBuf};

use rclinc_ui_model::{Language, Settings};

/// Finds out which language the user wants now.
#[derive(Debug, Clone)]
pub(crate) struct Words {
    config: PathBuf,
    of_system: Language,
}

impl Words {
    pub(crate) fn new(data_dir: PathBuf, of_system: Language) -> Self {
        Self {
            config: data_dir.join("config.toml"),
            of_system,
        }
    }

    /// The settings as they are in the file. What is wrong with it, the page tells.
    pub(crate) fn settings(&self) -> Settings {
        let text = fs::read_to_string(&self.config).unwrap_or_default();
        Settings::read(&text).unwrap_or_default()
    }

    pub(crate) fn language(&self) -> Language {
        self.settings().language.unwrap_or(self.of_system)
    }
}
