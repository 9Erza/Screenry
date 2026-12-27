// SPDX-License-Identifier: GPL-3.0-only
//! The diagnostic report a tester sends: in English, and never with a serial
//! number (SECURITY.md, section 3).

use super::cli::report;
use super::i18n::I18n;
use crate::core::display::Monitor;
use crate::core::profile::List;

pub struct Facts {
    pub version: &'static str,
    pub windows: String,
    pub graphics: Vec<String>,
    pub language: String,
    pub autostart: bool,
    pub monitors: Result<Vec<Monitor>, String>,
    pub profiles: List,
    pub log: Vec<String>,
}

pub fn text(i18n: &I18n, facts: &Facts) -> String {
    let mut lines = vec![
        i18n.t_args("report.title", &[("version", facts.version)]),
        i18n.t_args("report.windows", &[("build", &facts.windows)]),
    ];
    for name in &facts.graphics {
        lines.push(i18n.t_args("report.graphics", &[("name", name)]));
    }
    lines.push(i18n.t_args("report.language", &[("language", &facts.language)]));
    let autostart = match facts.autostart {
        true => "report.autostart_on",
        false => "report.autostart_off",
    };
    lines.push(i18n.t(autostart).to_owned());

    lines.push(String::new());
    lines.push(match &facts.monitors {
        Ok(monitors) => report::displays(i18n, monitors),
        Err(detail) => i18n.t_args("report.monitors_failed", &[("detail", detail)]),
    });

    lines.push(String::new());
    let count = facts.profiles.profiles.len().to_string();
    lines.push(i18n.t_args("report.profiles", &[("count", &count)]));
    for entry in &facts.profiles.profiles {
        lines.push(String::new());
        // A profile that cannot be written out is left out, never half shown.
        lines.extend(toml::to_string(&entry.profile.without_serials()));
    }
    for broken in &facts.profiles.broken {
        let file = [("file", broken.file.as_str())];
        lines.push(i18n.t_args("profile.broken", &file));
        lines.push(broken.reason.clone());
    }

    lines.push(String::new());
    let count = facts.log.len().to_string();
    lines.push(i18n.t_args("report.log", &[("count", &count)]));
    lines.extend(facts.log.iter().cloned());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::display::{Connector, Mode, OutputId, Scaling, Serial, SerialNumber};
    use crate::core::profile::{Entry, Profile};

    #[test]
    fn no_serial_number_anywhere() {
        let monitor = Monitor {
            output: OutputId {
                adapter: (0, 1),
                target: 1,
            },
            name: Some("LG".into()),
            model: None,
            serial: Serial::Usable(SerialNumber("SECRET".into())),
            connector: Connector::DisplayPort,
            connector_instance: 1,
            mode: Some(Mode {
                width: 1920,
                height: 1080,
                x: 0,
                y: 0,
                refresh: (60, 1),
                rotation: 0,
                scaling: Scaling::Identity,
            }),
        };
        let entry = Entry {
            file: "work.toml".into(),
            profile: Profile::capture("Work", std::slice::from_ref(&monitor)),
        };
        let facts = Facts {
            version: "0.0.0",
            windows: "1".into(),
            graphics: vec!["GPU".into()],
            language: "pl-PL".into(),
            autostart: false,
            monitors: Ok(vec![monitor]),
            profiles: List {
                profiles: vec![entry],
                broken: Vec::new(),
            },
            log: vec!["switch: Done".into()],
        };
        let report = text(&I18n::load("en"), &facts);
        assert!(!report.contains("SECRET"), "{report}");
        for part in ["GPU", "name = \"Work\"", "switch: Done", "1. LG (main)"] {
            assert!(report.contains(part), "{part}: {report}");
        }
        assert!(!report.contains("report."), "{report}");
    }
}
