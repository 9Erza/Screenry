// SPDX-License-Identifier: GPL-3.0-only
//! What the user touches: command line, tray, windows and language.

pub mod cli;
#[cfg(windows)]
mod commands;
mod i18n;
#[cfg(windows)]
mod session;

/// The language of the system, or English.
fn language() -> i18n::I18n {
    #[cfg(windows)]
    let system = crate::platform::ui_language();
    #[cfg(not(windows))]
    let system = String::new();
    i18n::I18n::load(&system)
}
