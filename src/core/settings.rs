// SPDX-License-Identifier: GPL-3.0-only
//! The choices of the user, in `settings.toml` next to the profiles.

use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "en", "pl" or empty: the language of Windows.
    pub language: String,
    /// Ctrl+Alt+Shift+0 turns every monitor off. Off until the user asks.
    pub sleep_shortcut: bool,
}

impl Settings {
    /// The defaults when there is no file or it cannot be read.
    pub fn load(file: &Path) -> Self {
        let text = fs::read_to_string(file).unwrap_or_default();
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, text)
    }
}
