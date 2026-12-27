// SPDX-License-Identifier: GPL-3.0-only
//! What the user touches: command line, tray, windows and language.

pub mod cli;
#[cfg(windows)]
mod commands;
#[cfg_attr(not(windows), allow(dead_code))]
mod diagnostic;
mod i18n;
#[cfg(windows)]
mod log;
#[cfg(windows)]
mod session;
#[cfg(windows)]
mod tray;

/// The language of the system, or English.
fn language() -> i18n::I18n {
    #[cfg(windows)]
    let system = crate::platform::ui_language();
    #[cfg(not(windows))]
    let system = String::new();
    #[cfg(windows)]
    i18n::I18n::choose(&session::chosen_language());
    i18n::I18n::load(&system)
}

/// The countdown of SECURITY.md, section 1: true when the user keeps the new
/// layout. `open`: whether there still is something to answer.
#[cfg(windows)]
fn keep_layout(i18n: &i18n::I18n, open: impl Fn() -> bool) -> bool {
    use crate::ui::dialog::{Spec, Tone, countdown};

    let spec = |seconds: u64| {
        let left = i18n.t_args("countdown.text", &[("seconds", &seconds.to_string())]);
        Spec {
            title: i18n.t("app.name").to_owned(),
            lines: vec![
                (Tone::Heading, i18n.t("countdown.heading").to_owned()),
                (Tone::Text, left),
                (Tone::Quiet, i18n.t("countdown.keys").to_owned()),
            ],
            yes: i18n.t("countdown.keep").to_owned(),
            no: i18n.t("countdown.back").to_owned(),
            ..Spec::default()
        }
    };
    countdown(15, spec, open)
}
