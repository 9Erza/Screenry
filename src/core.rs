// SPDX-License-Identifier: GPL-3.0-only
//! The engine: no system calls except plain files, builds and is tested on
//! every system.

pub mod display;
#[cfg(any(test, debug_assertions))]
#[allow(dead_code)] // failures are only for the tests
pub mod fake;
pub mod matching;
pub mod profile;
pub mod switch;
