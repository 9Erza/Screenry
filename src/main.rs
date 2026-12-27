// SPDX-License-Identifier: GPL-3.0-only
//! Screenry: monitor profiles that switch safely.
//! Design: docs/PLAN.md · Safety rules: SECURITY.md.

// The tray program has no console window; debug builds keep one.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod core;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    #[cfg(windows)]
    if !args.is_empty() {
        platform::attach_parent_console();
    }
    ExitCode::from(app::cli::run(&args))
}
