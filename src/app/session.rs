// SPDX-License-Identifier: GPL-3.0-only
//! The engine with the real monitors, and its answers as text for the user.
//! The command line and the tray share it.

use std::path::{Path, PathBuf};

use super::diagnostic::{self, Facts};
use super::i18n::I18n;
use super::log::Log;
use crate::core::display::{Monitor, OutputId, layout, same_layout};
use crate::core::matching::{self, Uncertain};
use crate::core::profile::{self, Entry, ImportError, List, Problem, Profile, Store};
use crate::core::settings::Settings;
use crate::core::switch::{Error, Platform, PlatformError, Step, Switcher};
use crate::platform::{Windows, graphics_adapters, local_time, ui_language, windows_build};

/// Before there is a session: the language is needed for everything.
pub fn chosen_language() -> String {
    let root = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    Settings::load(&Store::new(root.join("Screenry")).settings_file()).language
}

pub struct Session {
    pub i18n: I18n,
    platform: Box<dyn Platform>,
    switcher: Switcher,
    log: Log,
    fake: bool,
}

impl Session {
    pub fn open(i18n: I18n) -> Self {
        let folder = |variable: &str| {
            std::env::var_os(variable).map_or_else(std::env::temp_dir, PathBuf::from)
        };
        let file = folder("LOCALAPPDATA").join("Screenry").join("screenry.log");
        let log = Log::new(file, std::env::var("USERPROFILE").ok());
        #[cfg(debug_assertions)]
        if std::env::var_os("SCREENRY_FAKE").is_some() {
            let store = Store::new(std::env::temp_dir().join("Screenry-fake"));
            return Self {
                i18n,
                platform: Box::new(crate::core::fake::Fake::demo()),
                switcher: Switcher::new(store),
                log,
                fake: true,
            };
        }
        Self {
            i18n,
            platform: Box::new(Windows),
            switcher: Switcher::new(Store::new(folder("APPDATA").join("Screenry"))),
            log,
            fake: false,
        }
    }

    /// English; never a serial number.
    pub fn log(&self, text: &str) {
        self.log.write(&local_time(), text);
    }

    /// Debug builds with `SCREENRY_FAKE`: nothing real may be touched.
    pub fn is_fake(&self) -> bool {
        self.fake
    }

    pub fn settings(&self) -> Settings {
        Settings::load(&self.switcher.store().settings_file())
    }

    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let mut settings = self.settings();
        change(&mut settings);
        let saved = settings.save(&self.switcher.store().settings_file());
        saved.map_err(|e| self.message(&Error::File(e)))
    }

    pub fn modes(&mut self, output: OutputId) -> Vec<(u32, u32, u32)> {
        self.platform.modes(output)
    }

    /// The screens as arranged in the window; it has to be confirmed.
    pub fn try_layout(&mut self, monitors: &[Monitor]) -> Result<Step, String> {
        let profile = Profile::capture("", monitors);
        let step = self.switcher.try_layout(&mut *self.platform, &profile);
        self.report("arrange", step)
    }

    /// The text of the diagnostic report.
    pub fn diagnostic(&mut self) -> String {
        let english = I18n::english();
        let monitors = self.platform.monitors().map_err(|e| format!("{e:?}"));
        let facts = Facts {
            version: super::cli::VERSION,
            windows: windows_build(),
            graphics: graphics_adapters(),
            language: ui_language(),
            autostart: crate::platform::autostart(),
            monitors,
            profiles: self.list(),
            log: self.log.tail(100),
        };
        diagnostic::text(&english, &facts)
    }

    /// A switch waits for its confirmation.
    pub fn is_waiting(&self) -> bool {
        self.switcher.is_waiting()
    }

    pub fn can_undo(&self) -> bool {
        self.switcher.can_undo()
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

    /// Whether the current layout can be saved at all.
    pub fn check_layout(&mut self) -> Result<(), String> {
        self.capture("").map(|_| ())
    }

    /// A free and valid name, or why it is not.
    fn check_name(&self, name: &str, own: Option<&Path>) -> Result<String, String> {
        let max = profile::MAX_NAME.to_string();
        let name = profile::clean_name(name)
            .ok_or_else(|| self.i18n.t_args("profile.name_invalid", &[("max", &max)]))?;
        match self
            .list()
            .find(&name)
            .filter(|e| Some(e.file.as_path()) != own)
        {
            Some(_) => Err(self.i18n.t_args("profile.name_taken", &[("name", &name)])),
            None => Ok(name),
        }
    }

    pub fn save(&mut self, name: &str) -> Result<String, String> {
        let name = self.check_name(name, None)?;
        let profile = self.capture(&name)?;
        let saved = self.switcher.store().add(&profile);
        saved.map_err(|e| self.message(&Error::File(e)))?;
        Ok(self.i18n.t_args("profile.saved", &[("name", &name)]))
    }

    /// The same layout under another name; it stays confirmed.
    pub fn rename(&mut self, entry: &Entry, name: &str) -> Result<(), String> {
        let mut profile = entry.profile.clone();
        profile.name = self.check_name(name, Some(&entry.file))?;
        let saved = self.switcher.store().replace(&entry.file, &profile);
        saved.map_err(|e| self.message(&Error::File(e)))
    }

    /// Gives new profiles their shortcuts.
    pub fn give_shortcuts(&self) {
        let settings = self.settings();
        let taken = [settings.all_on(), settings.all_off()];
        self.switcher.store().give_shortcuts(&taken);
    }

    /// An empty text takes the shortcut away.
    pub fn set_shortcut(&self, entry: &Entry, shortcut: &str) -> Result<(), String> {
        let mut profile = entry.profile.clone();
        profile.shortcut = Some(shortcut.to_owned());
        let saved = self.switcher.store().replace(&entry.file, &profile);
        saved.map_err(|e| self.message(&Error::File(e)))
    }

    /// The current layout under the same name; it has to be confirmed again.
    pub fn update(&mut self, entry: &Entry) -> Result<(), String> {
        let mut profile = self.capture(&entry.profile.name)?;
        profile.shortcut.clone_from(&entry.profile.shortcut);
        let saved = self.switcher.store().replace(&entry.file, &profile);
        saved.map_err(|e| self.message(&Error::File(e)))
    }

    pub fn delete(&mut self, entry: &Entry) -> Result<(), String> {
        let deleted = self.switcher.store().delete(entry);
        deleted.map_err(|e| self.message(&Error::File(e)))
    }

    pub fn export(&mut self, entry: &Entry, file: &Path, serials: bool) -> Result<String, String> {
        let written = self.switcher.store().export(entry, file, serials);
        written.map_err(|e| self.message(&Error::File(e)))?;
        let name = entry.profile.name.as_str();
        Ok(self.i18n.t_args("profile.exported", &[("name", name)]))
    }

    pub fn import(&mut self, file: &Path) -> Result<String, String> {
        match self.switcher.store().import(file) {
            Ok(name) => Ok(self.i18n.t_args("profile.imported", &[("name", &name)])),
            Err(problem) => {
                self.log(&format!("not imported: {problem:?}"));
                let key = match problem {
                    ImportError::Unusable(Problem::Newer) => "error.import_newer",
                    _ => "error.import",
                };
                Err(self.i18n.t(key).to_owned())
            }
        }
    }

    pub fn switch(&mut self, entry: &Entry) -> Result<Step, String> {
        let step = self.switcher.switch(&mut *self.platform, entry);
        self.report("switch", step)
    }

    pub fn undo(&mut self) -> Result<Step, String> {
        let step = self.switcher.undo(&mut *self.platform);
        self.report("undo", step)
    }

    pub fn keep(&mut self) -> Result<(), String> {
        let kept = self.switcher.keep(&mut *self.platform);
        self.report("keep", kept)
    }

    pub fn go_back(&mut self) -> Result<(), String> {
        let back = self.switcher.go_back(&mut *self.platform);
        self.report("go back", back)
    }

    pub fn restore_all(&mut self) -> Result<Step, String> {
        let step = self.switcher.restore_all(&mut *self.platform);
        self.report("turn on all", step)
    }

    fn report<T: std::fmt::Debug>(
        &self,
        what: &str,
        result: Result<T, Error>,
    ) -> Result<T, String> {
        match result {
            Ok(done) => {
                self.log(&format!("{what}: {done:?}"));
                Ok(done)
            }
            Err(e) => {
                self.log(&format!("{what} did not end as asked"));
                Err(self.message(&e))
            }
        }
    }

    /// Finishes what a killed Screenry left. What the user should be told.
    pub fn recover(&mut self) -> Option<String> {
        match self.switcher.recover(&mut *self.platform) {
            Ok(false) => None,
            Ok(true) => {
                self.log("the layout from before an interrupted switch is back");
                Some(self.i18n.t("switch.recovered").to_owned())
            }
            Err(e) => Some(self.message(&e)),
        }
    }

    fn message(&self, error: &Error) -> String {
        self.log(&format!("error: {error:?}"));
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
