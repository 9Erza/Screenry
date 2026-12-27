// SPDX-License-Identifier: GPL-3.0-only
//! The engine with the real monitors, and its answers as text for the user.
//! The command line and the tray share it.

use std::path::PathBuf;

use super::i18n::I18n;
use crate::core::display::{Monitor, layout, same_layout};
use crate::core::matching::{self, Uncertain};
use crate::core::profile::{self, Entry, List, Problem, Profile, Store};
use crate::core::switch::{Error, Platform, PlatformError, Step, Switcher};
use crate::platform::Windows;

pub struct Session {
    pub i18n: I18n,
    platform: Box<dyn Platform>,
    switcher: Switcher,
}

impl Session {
    pub fn open(i18n: I18n) -> Self {
        #[cfg(debug_assertions)]
        if std::env::var_os("SCREENRY_FAKE").is_some() {
            let store = Store::new(std::env::temp_dir().join("Screenry-fake"));
            return Self {
                i18n,
                platform: Box::new(crate::core::fake::Fake::demo()),
                switcher: Switcher::new(store),
            };
        }
        let root = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
        Self {
            i18n,
            platform: Box::new(Windows),
            switcher: Switcher::new(Store::new(root.join("Screenry"))),
        }
    }

    pub fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        let monitors = self.platform.monitors();
        monitors.map_err(|e| self.message(&Error::Platform(e)))
    }

    pub fn list(&self) -> List {
        self.switcher.store().list()
    }

    /// The profile whose layout is on now.
    pub fn active(&mut self, list: &List) -> Option<usize> {
        let monitors = self.platform.monitors().ok()?;
        let now = layout(&monitors);
        list.profiles.iter().position(|e| {
            matching::find(&e.profile, &monitors).is_ok_and(|m| same_layout(&m.layout, &now))
        })
    }

    /// The current layout as a profile that can be saved.
    fn capture(&mut self, name: &str) -> Result<Profile, String> {
        let profile = Profile::capture(name, &self.monitors()?);
        match profile.problem() {
            None => Ok(profile),
            Some(Problem::Duplicated) => Err(self.i18n.t("profile.duplicated").to_owned()),
            Some(_) => Err(self.i18n.t("profile.unusable").to_owned()),
        }
    }

    /// A free and valid name, or why it is not.
    pub fn check_name(&self, name: &str) -> Result<String, String> {
        let max = profile::MAX_NAME.to_string();
        let name = profile::clean_name(name)
            .ok_or_else(|| self.i18n.t_args("profile.name_invalid", &[("max", &max)]))?;
        match self.list().find(&name) {
            Some(_) => Err(self.i18n.t_args("profile.name_taken", &[("name", &name)])),
            None => Ok(name),
        }
    }

    pub fn save(&mut self, name: &str) -> Result<String, String> {
        let name = self.check_name(name)?;
        let profile = self.capture(&name)?;
        let saved = self.switcher.store().add(&profile);
        saved.map_err(|e| self.message(&Error::File(e)))?;
        Ok(self.i18n.t_args("profile.saved", &[("name", &name)]))
    }

    pub fn switch(&mut self, entry: &Entry) -> Result<Step, String> {
        let step = self.switcher.switch(&mut *self.platform, entry);
        step.map_err(|e| self.message(&e))
    }

    pub fn keep(&mut self) -> Result<(), String> {
        let kept = self.switcher.keep(&mut *self.platform);
        kept.map_err(|e| self.message(&e))
    }

    pub fn go_back(&mut self) -> Result<(), String> {
        let back = self.switcher.go_back(&mut *self.platform);
        back.map_err(|e| self.message(&e))
    }

    pub fn restore_all(&mut self) -> Result<Step, String> {
        let step = self.switcher.restore_all(&mut *self.platform);
        step.map_err(|e| self.message(&e))
    }

    /// Finishes what a killed Screenry left. What the user should be told.
    pub fn recover(&mut self) -> Option<String> {
        match self.switcher.recover(&mut *self.platform) {
            Ok(false) => None,
            Ok(true) => Some(self.i18n.t("switch.recovered").to_owned()),
            Err(e) => Some(self.message(&e)),
        }
    }

    fn message(&self, error: &Error) -> String {
        let i18n = &self.i18n;
        let simple = |key: &str| i18n.t(key).to_owned();
        let with_code = |key: &str, e: &PlatformError| match e {
            PlatformError::Remote => simple("error.remote"),
            PlatformError::Code(code) => i18n.t_args(key, &[("code", &code.to_string())]),
        };
        match error {
            Error::Busy => simple("error.busy"),
            Error::Platform(e) => with_code("error.displays", e),
            Error::Uncertain(Uncertain::Missing(name)) => {
                i18n.t_args("error.missing", &[("monitor", name)])
            }
            Error::Uncertain(Uncertain::Ambiguous(name)) => {
                i18n.t_args("error.ambiguous", &[("monitor", name)])
            }
            Error::NoScreen => simple("error.no_screen"),
            Error::Rejected(e) => with_code("error.rejected", e),
            Error::Failed(e) => with_code("error.failed", e),
            Error::Different => simple("error.different"),
            Error::NotAll => simple("error.not_all"),
            Error::NotRestored => simple("error.not_restored"),
            Error::File(e) => i18n.t_args("error.file", &[("detail", &e.to_string())]),
        }
    }
}
