// SPDX-License-Identifier: GPL-3.0-only
//! Colours of the menu and the windows: one soft light theme, or the system
//! colours in high contrast. Only documented calls; nothing from uxtheme.

use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    COLOR_3DFACE, COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
    COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::w;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// High contrast: system colours, every box outlined.
    pub contrast: bool,
    pub bg: COLORREF,
    /// The title bar.
    pub side: COLORREF,
    /// The menu, fields, buttons.
    pub surface: COLORREF,
    /// Hover.
    pub raised: COLORREF,
    /// Separators.
    pub line: COLORREF,
    /// Outlines of controls.
    pub strong: COLORREF,
    pub text: COLORREF,
    pub dim: COLORREF,
    /// Disabled.
    pub faint: COLORREF,
    pub accent: COLORREF,
    pub accent_hover: COLORREF,
    pub on_accent: COLORREF,
    pub danger: COLORREF,
}

const fn rgb(hex: u32) -> COLORREF {
    // COLORREF is 0x00BBGGRR.
    COLORREF(((hex & 0xFF) << 16) | (hex & 0xFF00) | (hex >> 16))
}

/// Soft and warm: no pure white, no pure black.
const SOFT: Palette = Palette {
    contrast: false,
    bg: rgb(0xF3F1ED),
    side: rgb(0xEAE7E1),
    surface: rgb(0xFBFAF8),
    raised: rgb(0xE8E4DD),
    line: rgb(0xDDD8CF),
    strong: rgb(0xB4ACA0),
    text: rgb(0x2B2723),
    dim: rgb(0x58524B),
    faint: rgb(0x726B62),
    accent: rgb(0x2E6C74),
    accent_hover: rgb(0x245960),
    on_accent: rgb(0xFFFFFF),
    danger: rgb(0xA63A34),
};

fn high_contrast() -> Option<Palette> {
    let mut info = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is writable and its size is set.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cbSize,
            Some((&raw mut info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    if !info.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return None;
    }
    // SAFETY: no pointers.
    let sys = |index: SYS_COLOR_INDEX| COLORREF(unsafe { GetSysColor(index) });
    let (window, text) = (sys(COLOR_WINDOW), sys(COLOR_WINDOWTEXT));
    let (selected, on_selected) = (sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHTTEXT));
    let outline = sys(COLOR_BTNTEXT);
    Some(Palette {
        contrast: true,
        bg: window,
        side: window,
        surface: window,
        raised: sys(COLOR_3DFACE),
        line: outline,
        strong: outline,
        text,
        dim: text,
        // Disabled controls have to look it.
        faint: sys(COLOR_GRAYTEXT),
        accent: selected,
        accent_hover: selected,
        on_accent: on_selected,
        danger: text,
    })
}

/// Whether the taskbar is light: it has its own switch.
pub fn taskbar_light() -> bool {
    match high_contrast() {
        // COLORREF is 0x00BBGGRR; the green channel stands for brightness.
        Some(palette) => (palette.bg.0 >> 8) & 0xFF > 0x7F,
        None => taskbar_switch_light(),
    }
}

/// The taskbar switch of Windows Settings; light when it cannot be read.
fn taskbar_switch_light() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` is writable and `size` is its byte length.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    result.is_err() || value != 0
}

pub fn palette() -> Palette {
    high_contrast().unwrap_or(SOFT)
}

/// On Windows 11 the title bar takes the colours of the window.
pub fn title_bar(window: HWND, palette: &Palette) {
    let default = COLORREF(DWMWA_COLOR_DEFAULT);
    let colors = if palette.contrast {
        [default, default]
    } else {
        [palette.side, palette.text]
    };
    for (attribute, color) in [DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR]
        .into_iter()
        .zip(colors)
    {
        // SAFETY: the attribute is a COLORREF of the given size. Windows 10
        // refuses it and keeps its own colours.
        let _ = unsafe {
            DwmSetWindowAttribute(
                window,
                attribute,
                (&raw const color).cast(),
                size_of::<COLORREF>() as u32,
            )
        };
    }
}
