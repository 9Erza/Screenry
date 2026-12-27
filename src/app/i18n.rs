// SPDX-License-Identifier: GPL-3.0-only
//! Every user-visible string goes through here; no text is hard-coded in Rust.
//!
//! Languages are the files in `locales/`, embedded by `build.rs`.
//! Fallback chain: system language -> English -> the key itself.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

type Strings = HashMap<String, String>;

/// The language the user chose: 0 = that of the system.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

#[derive(Clone)]
pub struct I18n {
    system: Strings,
    english: Strings,
    polish: Strings,
    /// The choice of the user does not change this one.
    fixed: bool,
}

impl I18n {
    /// `system` is the display language of the system, e.g. "pl-PL".
    pub fn load(system: &str) -> Self {
        let code = system.split(['-', '_']).next().unwrap_or("").to_lowercase();
        Self {
            system: strings(&code),
            english: strings("en"),
            polish: strings("pl"),
            fixed: false,
        }
    }

    /// For the diagnostic report.
    pub fn english() -> Self {
        Self {
            fixed: true,
            ..Self::load("en")
        }
    }

    /// "en", "pl" or anything else for the language of the system.
    pub fn choose(language: &str) {
        let chosen = match language {
            "en" => 1,
            "pl" => 2,
            _ => 0,
        };
        CHOSEN.store(chosen, Ordering::Relaxed);
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        let chosen = match self.fixed {
            true => 0,
            false => CHOSEN.load(Ordering::Relaxed),
        };
        let active = match chosen {
            1 => &self.english,
            2 => &self.polish,
            _ => &self.system,
        };
        active
            .get(key)
            .or_else(|| self.english.get(key))
            .map_or(key, String::as_str)
    }

    /// `t` with `{name}` placeholders replaced.
    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.t(key).to_owned();
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

/// Empty for an unknown language. The tests prove that every file parses.
fn strings(code: &str) -> Strings {
    embedded::EMBEDDED
        .iter()
        .find(|(file, _)| *file == code)
        .and_then(|(_, text)| toml::from_str::<HashMap<String, Strings>>(text).ok())
        .and_then(|mut tables| tables.remove("strings"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}'))
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn every_language_has_the_english_keys_and_placeholders() {
        let en = strings("en");
        assert!(!en.is_empty());
        assert!(embedded::EMBEDDED.iter().any(|(code, _)| *code == "pl"));
        for (code, _) in embedded::EMBEDDED {
            let other = strings(code);
            let keys = |s: &Strings| s.keys().cloned().collect::<BTreeSet<_>>();
            assert_eq!(keys(&en), keys(&other), "locales/{code}.toml: keys differ");
            for (key, text) in &en {
                assert_eq!(
                    placeholders(text),
                    placeholders(&other[key]),
                    "locales/{code}.toml: placeholders differ for {key}"
                );
            }
        }
    }

    #[test]
    fn polish_on_a_polish_system_and_english_otherwise() {
        assert_eq!(I18n::load("pl-PL").t("number.decimal"), ",");
        assert_eq!(I18n::load("de-DE").t("number.decimal"), ".");
        assert_eq!(I18n::load("").t("number.decimal"), ".");
        assert_eq!(I18n::load("pl-PL").t("no.such.key"), "no.such.key");
    }
}
