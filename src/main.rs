// SPDX-License-Identifier: GPL-3.0-only
//! Screenry: monitor profiles that switch safely.
//! Design: docs/PLAN.md · Safety rules: SECURITY.md.

mod app;
#[cfg_attr(not(windows), allow(dead_code))]
#[cfg_attr(debug_assertions, allow(dead_code))] // `core::fake` is there for tests too
mod core;
#[cfg(windows)]
mod platform;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    ExitCode::from(app::cli::run(&args))
}
