// SPDX-License-Identifier: GPL-3.0-only
//! Plain Win32 windows: the tray menu and the small windows. Painting comes
//! from Affix, by the same author.

pub mod dialog;
pub mod draw;
pub mod files;
mod flyout;
mod look;
pub mod mark;
pub mod menu;
pub mod theme;

use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, TranslateMessage};

/// Resource ID of the program icon (build.rs).
pub const ICON_RESOURCE: usize = 1;

/// Every message loop ends up here.
pub fn dispatch(message: &MSG) {
    if menu::handle_message(message) || dialog::handle_message(message) {
        return;
    }
    // SAFETY: a message just received.
    unsafe {
        let _ = TranslateMessage(message);
        DispatchMessageW(message);
    }
}

/// With the final NUL. Keep it alive while Windows reads it.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
