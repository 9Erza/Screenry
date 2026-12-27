// SPDX-License-Identifier: GPL-3.0-only
//! Profiles: the model and its files. One TOML file per profile, written to a
//! temporary file first, so that a crash never leaves half a profile. A broken
//! file is reported and left alone; it never blocks the others.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::display::{Connector, Mode, Model, Monitor, Serial, SerialNumber};

const VERSION: u32 = 1;
/// A profile file is a few kilobytes; more is not one.
const MAX_IMPORT: u64 = 64 * 1024;
/// Characters in a profile name.
pub const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    version: u32,
    pub name: String,
    /// The user has seen this layout working and kept it.
    #[serde(default)]
    pub confirmed: bool,
    /// As text; none written = not chosen yet, empty = no shortcut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Every monitor that was connected, also the ones turned off.
    #[serde(default, rename = "monitor")]
    pub monitors: Vec<Saved>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub name: Option<String>,
    pub serial: Option<SerialNumber>,
    pub connector: Connector,
    pub connector_instance: u32,
    pub model: Option<Model>,
    /// `None`: turned off. The main monitor is the one at (0, 0).
    pub mode: Option<Mode>,
}

/// Why a layout cannot be a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Written by a newer Screenry.
    Newer,
    /// Every monitor is off.
    NoScreen,
    /// Two monitors show the same picture.
    Duplicated,
    /// A value no working layout has.
    Value,
}

impl Profile {
    pub fn capture(name: &str, monitors: &[Monitor]) -> Self {
        Self {
            version: VERSION,
            name: name.to_owned(),
            confirmed: false,
            shortcut: None,
            monitors: monitors
                .iter()
                .map(|m| Saved {
                    name: m.name.clone(),
                    serial: match &m.serial {
                        Serial::Usable(number) => Some(number.clone()),
                        Serial::Missing | Serial::Unknown => None,
                    },
                    connector: m.connector,
                    connector_instance: m.connector_instance,
                    model: m.model.clone(),
                    mode: m.mode,
                })
                .collect(),
        }
    }

    /// For places that leave this computer (SECURITY.md, section 3).
    pub fn without_serials(&self) -> Self {
        let mut profile = self.clone();
        profile.monitors.iter_mut().for_each(|m| m.serial = None);
        profile
    }

    /// The file may have been edited by hand, so nothing in it is trusted.
    pub fn problem(&self) -> Option<Problem> {
        if self.version != VERSION {
            return Some(Problem::Newer);
        }
        let modes: Vec<&Mode> = self
            .monitors
            .iter()
            .filter_map(|m| m.mode.as_ref())
            .collect();
        if modes.is_empty() {
            return Some(Problem::NoScreen);
        }
        let duplicated =
            |(n, a): (usize, &&Mode)| modes[..n].iter().any(|b| (a.x, a.y) == (b.x, b.y));
        if modes.iter().enumerate().any(duplicated) {
            return Some(Problem::Duplicated);
        }
        let sound = |m: &&Mode| {
            m.width > 0
                && m.height > 0
                && (m.refresh.0 == 0) == (m.refresh.1 == 0)
                && matches!(m.rotation, 0 | 90 | 180 | 270)
        };
        let main = modes.iter().any(|m| m.is_main());
        (!main || !modes.iter().all(sound)).then_some(Problem::Value)
    }
}

/// Why a file cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// Reading or writing failed, or it is not a profile file. English, for
    /// the log; never quotes the contents.
    File(String),
    Unusable(Problem),
}

/// The name as it will be stored; `None` when it cannot be a name.
pub fn clean_name(name: &str) -> Option<String> {
    let name = name.trim();
    let sound =
        !name.is_empty() && name.chars().count() <= MAX_NAME && !name.chars().any(char::is_control);
    sound.then(|| name.to_owned())
}

/// "Name", "Name (2)", ... never longer than a name may be.
fn numbered(name: &str, n: usize) -> String {
    if n == 1 {
        return name.to_owned();
    }
    let number = format!(" ({n})");
    let room = MAX_NAME - number.len();
    let start: String = name.chars().take(room).collect();
    format!("{}{number}", start.trim_end())
}

/// A file name for a profile, safe on every system. Not unique.
pub fn file_stem(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = safe.trim();
    // Names of devices in Windows, e.g. "con.toml".
    let lower = safe.to_lowercase();
    let port = |prefix| {
        let rest = lower.strip_prefix(prefix);
        rest.is_some_and(|r| r.chars().count() == 1)
    };
    if matches!(lower.as_str(), "con" | "prn" | "aux" | "nul") || port("com") || port("lpt") {
        return format!("_{safe}");
    }
    safe.to_owned()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub file: PathBuf,
    pub profile: Profile,
}

#[derive(Debug, PartialEq)]
pub struct Broken {
    /// Without the folder.
    pub file: String,
    /// English, for the log; never quotes the contents.
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct List {
    /// By name.
    pub profiles: Vec<Entry>,
    pub broken: Vec<Broken>,
}

impl List {
    pub fn find(&self, name: &str) -> Option<&Entry> {
        let wanted = name.trim().to_lowercase();
        self.profiles
            .iter()
            .find(|e| e.profile.name.to_lowercase() == wanted)
    }
}

/// The folder with the files of Screenry.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.toml")
    }

    fn folder(&self) -> PathBuf {
        self.root.join("profiles")
    }

    fn pending(&self) -> PathBuf {
        self.root.join("pending.toml")
    }

    pub fn list(&self) -> List {
        let mut list = List::default();
        // No folder: no profile yet.
        let Ok(files) = fs::read_dir(self.folder()) else {
            return list;
        };
        for file in files.filter_map(Result::ok).map(|f| f.path()) {
            if file.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            match read(&file).and_then(|p| match p.problem() {
                Some(problem) => Err(format!("{problem:?}")),
                None => Ok(p),
            }) {
                Ok(profile) => list.profiles.push(Entry { file, profile }),
                Err(reason) => list.broken.push(Broken {
                    file: file
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    reason,
                }),
            }
        }
        list.profiles
            .sort_by_cached_key(|e| (e.profile.name.to_lowercase(), e.file.clone()));
        list.broken.sort_by(|a, b| a.file.cmp(&b.file));
        list
    }

    /// Writes a new profile. The caller has checked that the name is free;
    /// another profile's file is never replaced, not even a broken one.
    pub fn add(&self, profile: &Profile) -> io::Result<()> {
        let stem = file_stem(&profile.name);
        let folder = self.folder();
        let file = (1..)
            .map(|n| match n {
                1 => folder.join(format!("{stem}.toml")),
                n => folder.join(format!("{stem} ({n}).toml")),
            })
            .find(|f| !f.exists())
            .ok_or(io::ErrorKind::AlreadyExists)?;
        write(&file, profile)
    }

    pub fn replace(&self, file: &Path, profile: &Profile) -> io::Result<()> {
        write(file, profile)
    }

    /// A copy of a profile for another place. Serial numbers stay here unless
    /// the user asks (SECURITY.md, section 3). A confirmation does not travel.
    pub fn export(&self, entry: &Entry, file: &Path, serials: bool) -> io::Result<()> {
        let mut profile = entry.profile.clone();
        profile.confirmed = false;
        profile.shortcut = None;
        if !serials {
            profile = profile.without_serials();
        }
        let text = toml::to_string(&profile).map_err(io::Error::other)?;
        fs::write(file, text)
    }

    /// Adds the profile of a file from outside, under a free name, which is
    /// returned. It has to be confirmed at its first switch.
    pub fn import(&self, file: &Path) -> Result<String, ImportError> {
        let failed = |e: io::Error| ImportError::File(e.kind().to_string());
        if fs::metadata(file).map_err(failed)?.len() > MAX_IMPORT {
            return Err(ImportError::File("too big".into()));
        }
        let mut profile = read(file).map_err(ImportError::File)?;
        if let Some(problem) = profile.problem() {
            return Err(ImportError::Unusable(problem));
        }
        let name = clean_name(&profile.name).ok_or(ImportError::Unusable(Problem::Value))?;
        let list = self.list();
        profile.name = (1..)
            .map(|n| numbered(&name, n))
            .find(|name| list.find(name).is_none())
            .unwrap_or(name);
        profile.confirmed = false;
        profile.shortcut = None;
        self.add(&profile).map_err(failed)?;
        Ok(profile.name)
    }

    /// Every profile that never had a shortcut gets the first free
    /// Ctrl+Alt+digit. `taken`: the shortcuts of other functions.
    pub fn give_shortcuts(&self, taken: &[&str]) {
        let list = self.list();
        let mut taken: Vec<String> = taken.iter().map(|&t| t.to_owned()).collect();
        let set = list
            .profiles
            .iter()
            .filter_map(|e| e.profile.shortcut.clone());
        taken.extend(set);
        for entry in &list.profiles {
            if entry.profile.shortcut.is_some() {
                continue;
            }
            let free = (1..=9)
                .map(|n| format!("Ctrl+Alt+{n}"))
                .find(|s| !taken.contains(s))
                .unwrap_or_default();
            taken.push(free.clone());
            let mut profile = entry.profile.clone();
            profile.shortcut = Some(free);
            // Not written: it is tried again at the next look.
            let _ = write(&entry.file, &profile);
        }
    }

    /// Marks the profile as seen working, unless its file has another layout
    /// by now.
    pub fn confirm(&self, entry: &Entry) -> io::Result<()> {
        if read(&entry.file).as_ref() != Ok(&entry.profile) {
            return Ok(());
        }
        let mut profile = entry.profile.clone();
        profile.confirmed = true;
        write(&entry.file, &profile)
    }

    pub fn delete(&self, entry: &Entry) -> io::Result<()> {
        fs::remove_file(&entry.file)
    }

    /// The layout to return to if Screenry does not live to finish a switch.
    pub fn write_pending(&self, before: &Profile) -> io::Result<()> {
        write(&self.pending(), before)
    }

    /// `Some(None)`: there is one, but it cannot be read.
    pub fn read_pending(&self) -> Option<Option<Profile>> {
        let file = self.pending();
        file.exists().then(|| read(&file).ok())
    }

    #[cfg(test)]
    pub fn break_pending(&self) {
        let _ = fs::write(self.pending(), "half a fi");
    }

    pub fn clear_pending(&self) -> io::Result<()> {
        match fs::remove_file(self.pending()) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Held during a switch; `None` when another copy of Screenry has it. The
    /// system releases it even when the program is killed.
    pub fn lock(&self) -> io::Result<Option<File>> {
        fs::create_dir_all(&self.root)?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.root.join("switch.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

fn read(file: &Path) -> Result<Profile, String> {
    let text = fs::read_to_string(file).map_err(|e| e.kind().to_string())?;
    // `message` alone: the full error quotes the line, maybe a serial number.
    toml::from_str(&text).map_err(|e| e.message().to_owned())
}

fn write(file: &Path, profile: &Profile) -> io::Result<()> {
    let text = toml::to_string(profile).map_err(io::Error::other)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("tmp");
    let mut out = File::create(&new)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()?;
    drop(out);
    fs::rename(&new, file)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::core::fake::monitor;

    /// A folder of its own for each test.
    pub fn store(test: &str) -> Store {
        let root = std::env::temp_dir().join(format!("screenry-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Store::new(root)
    }

    fn sample(name: &str) -> Profile {
        let mut off = monitor(2, "B", Some("S2"), None);
        off.connector = Connector::Other(9);
        off.model = None;
        off.name = None;
        Profile::capture(name, &[monitor(1, "A", None, Some((0, 0))), off])
    }

    #[test]
    fn a_profile_survives_the_file() {
        let store = store("roundtrip");
        let profile = sample("Praca: dom/biuro");
        store.add(&profile).unwrap();
        let list = store.list();
        assert_eq!(list.profiles[0].profile, profile);
        assert_eq!(
            list.profiles[0].file.file_name().unwrap(),
            "Praca_ dom_biuro.toml"
        );
        assert!(list.broken.is_empty());
        assert!(list.find(" PRACA: dom/biuro ").is_some());
        assert_eq!(
            fs::read_dir(store.folder()).unwrap().count(),
            1,
            "no .tmp left"
        );
    }

    #[test]
    fn a_profile_changed_or_deleted_meanwhile_is_not_confirmed() {
        let store = store("confirm");
        store.add(&sample("x")).unwrap();
        let old = store.list().profiles[0].clone();
        let mut new = old.profile.clone();
        new.monitors.pop();
        store.replace(&old.file, &new).unwrap();
        store.confirm(&old).unwrap();
        assert_eq!(store.list().profiles[0].profile, new);
        store.delete(&old).unwrap();
        store.confirm(&old).unwrap();
        assert!(store.list().profiles.is_empty());
    }

    #[test]
    fn different_names_never_share_a_file() {
        let store = store("names");
        for name in ["a/b", "a:b", "a?b"] {
            store.add(&sample(name)).unwrap();
        }
        let names: Vec<_> = store
            .list()
            .profiles
            .into_iter()
            .map(|e| e.profile.name)
            .collect();
        assert_eq!(names, ["a/b", "a:b", "a?b"]);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_stem("..\\..\\x"), "______x");
        assert_eq!(file_stem("CON"), "_CON");
        assert_eq!(file_stem("com1"), "_com1");
        assert_eq!(file_stem("Łóżko ."), "Łóżko _");
        assert_eq!(clean_name("  Gry "), Some("Gry".into()));
        assert_eq!(clean_name(" "), None);
        assert_eq!(clean_name("a\nb"), None);
        assert_eq!(clean_name(&"x".repeat(MAX_NAME + 1)), None);
    }

    #[test]
    fn broken_files_do_not_block_the_others_and_are_kept() {
        let store = store("broken");
        store.add(&sample("good")).unwrap();
        let put = |name: &str, text: &str| fs::write(store.folder().join(name), text).unwrap();
        put("half.toml", "version = 1\nname = \"half");
        put("bad.toml", "serial = SECRET\n");
        let mut newer = sample("newer");
        newer.version = 2;
        put("newer.toml", &toml::to_string(&newer).unwrap());
        put("notes.txt", "not a profile");
        let list = store.list();
        assert_eq!(list.profiles.len(), 1);
        let files: Vec<_> = list.broken.iter().map(|b| b.file.as_str()).collect();
        assert_eq!(files, ["bad.toml", "half.toml", "newer.toml"]);
        assert!(!format!("{:?}", list.broken).contains("SECRET"));
        store.add(&sample("half")).unwrap();
        assert_eq!(
            store.list().broken.len(),
            3,
            "the broken file was not replaced"
        );
    }

    #[test]
    fn layouts_that_cannot_work_are_refused() {
        let at = |places: &[Option<(i32, i32)>]| {
            let monitors: Vec<_> = (1..)
                .zip(places)
                .map(|(n, p)| monitor(n, "A", None, *p))
                .collect();
            Profile::capture("x", &monitors)
        };
        assert_eq!(at(&[Some((0, 0)), Some((1920, 0))]).problem(), None);
        assert_eq!(at(&[None, None]).problem(), Some(Problem::NoScreen));
        assert_eq!(
            at(&[Some((0, 0)), Some((0, 0))]).problem(),
            Some(Problem::Duplicated)
        );
        assert_eq!(at(&[Some((5, 0))]).problem(), Some(Problem::Value));
        let mut zero = at(&[Some((0, 0))]);
        zero.monitors[0].mode.as_mut().unwrap().width = 0;
        assert_eq!(zero.problem(), Some(Problem::Value));
    }

    #[test]
    fn an_exported_profile_comes_back_without_serials_and_unconfirmed() {
        let from = store("export");
        let mut profile = sample("Dom");
        profile.confirmed = true;
        from.add(&profile).unwrap();
        let entry = from.list().profiles[0].clone();
        let file = from.root.join("out.toml");

        from.export(&entry, &file, false).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("S2"));
        from.export(&entry, &file, true).unwrap();
        assert!(fs::read_to_string(&file).unwrap().contains("S2"));

        // The name is taken: the imported one gets a number.
        assert_eq!(from.import(&file), Ok("Dom (2)".to_owned()));
        let added = from.list().find("dom (2)").unwrap().profile.clone();
        assert!(!added.confirmed);
        assert_eq!(added.monitors, profile.monitors);
    }

    #[test]
    fn profiles_get_different_shortcuts_and_keep_them() {
        let store = store("shortcuts");
        for name in ["a", "b", "c"] {
            store.add(&sample(name)).unwrap();
        }
        let mut own = store.list().profiles[1].clone();
        own.profile.shortcut = Some("Ctrl+Alt+1".into());
        store.replace(&own.file, &own.profile).unwrap();
        store.give_shortcuts(&["Ctrl+Alt+2"]);
        let got: Vec<_> = store
            .list()
            .profiles
            .into_iter()
            .filter_map(|e| e.profile.shortcut)
            .collect();
        assert_eq!(got, ["Ctrl+Alt+3", "Ctrl+Alt+1", "Ctrl+Alt+4"]);
    }

    #[test]
    fn a_wrong_file_is_not_imported() {
        let store = store("import");
        fs::create_dir_all(&store.root).unwrap();
        let file = store.root.join("in.toml");
        let put = |text: &str| fs::write(&file, text).unwrap();
        put("serial = SECRET");
        let refused = store.import(&file).unwrap_err();
        assert!(matches!(&refused, ImportError::File(why) if !why.contains("SECRET")));
        put(&"#".repeat(MAX_IMPORT as usize + 1));
        assert!(matches!(store.import(&file), Err(ImportError::File(_))));
        put("version = 1\nname = \"x\"");
        assert_eq!(
            store.import(&file),
            Err(ImportError::Unusable(Problem::NoScreen))
        );
        assert!(store.list().profiles.is_empty());
        assert_eq!(numbered(&"x".repeat(MAX_NAME), 2).chars().count(), MAX_NAME);
    }

    #[test]
    fn only_one_holds_the_lock() {
        let store = store("lock");
        let first = store.lock().unwrap();
        assert!(first.is_some());
        assert!(store.lock().unwrap().is_none());
        drop(first);
        assert!(store.lock().unwrap().is_some());
    }
}
