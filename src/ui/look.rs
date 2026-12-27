// SPDX-License-Identifier: GPL-3.0-only
//! What painting needs: colours, fonts and flicker-free drawing.

use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT,
    DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW,
    FW_BOLD, FW_NORMAL, GetDC, GetTextExtentPoint32W, GetTextFaceW, HBRUSH, HDC, HFONT, HGDIOBJ,
    ReleaseDC, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::WindowsAndMessaging::{NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS};

use super::draw::{Area, Canvas};
use super::theme::Palette;

pub struct Fonts {
    pub normal: HFONT,
    pub bold: HFONT,
    pub small: HFONT,
    pub title: HFONT,
}

pub struct Look {
    pub palette: Palette,
    pub bg_brush: HBRUSH,
    pub surface_brush: HBRUSH,
    pub dpi: u32,
    pub fonts: Fonts,
}

impl Look {
    pub fn new(palette: Palette, dpi: u32) -> Rc<Self> {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        // SAFETY: `metrics` is writable and its size is set.
        let _ = unsafe {
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                metrics.cbSize,
                Some((&raw mut metrics).cast()),
                0,
                dpi,
            )
        };
        let base = metrics.lfMessageFont;
        // `size` in logical pixels. Segoe UI Variable is the Windows 11 face;
        // without it the message font of the system is used.
        let font = |size: f32, weight: u32, face: &str| {
            let mut logical = windows::Win32::Graphics::Gdi::LOGFONTW {
                lfHeight: -((size * dpi as f32 / 96.0).round() as i32),
                lfWidth: 0,
                lfWeight: weight as i32,
                lfCharSet: DEFAULT_CHARSET,
                ..base
            };
            logical.lfFaceName = [0; 32];
            for (to, from) in logical.lfFaceName.iter_mut().zip(face.encode_utf16()) {
                *to = from;
            }
            // SAFETY: a complete structure.
            let made = unsafe { CreateFontIndirectW(&logical) };
            if has_face(made, face) {
                return made;
            }
            // SAFETY: created above and never selected.
            let _ = unsafe { DeleteObject(made.into()) };
            logical.lfFaceName = base.lfFaceName;
            // SAFETY: a complete structure.
            unsafe { CreateFontIndirectW(&logical) }
        };
        let (body, display) = ("Segoe UI Variable Text", "Segoe UI Variable Display");
        // SAFETY: plain colour values.
        let brush = |color: COLORREF| unsafe { CreateSolidBrush(color) };
        Rc::new(Self {
            palette,
            bg_brush: brush(palette.bg),
            surface_brush: brush(palette.surface),
            dpi,
            fonts: Fonts {
                normal: font(13.0, FW_NORMAL.0, body),
                bold: font(13.0, FW_BOLD.0, body),
                small: font(12.0, FW_NORMAL.0, body),
                title: font(18.0, FW_BOLD.0, display),
            },
        })
    }

    pub fn px(&self, logical: i32) -> i32 {
        logical * self.dpi as i32 / 96
    }

    /// Width of `text` in logical pixels.
    pub fn measure(&self, window: HWND, text: &str, font: HFONT) -> i32 {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: our window; the DC is released below, `size` is writable.
        unsafe {
            let dc = GetDC(Some(window));
            let old = SelectObject(dc, font.into());
            let _ = GetTextExtentPoint32W(dc, &text, &mut size);
            SelectObject(dc, old);
            ReleaseDC(Some(window), dc);
        }
        size.cx * 96 / self.dpi as i32 + 1
    }

    /// Height of `text` wrapped to `width` logical pixels.
    pub fn wrapped_height(&self, window: HWND, text: &str, width: i32, font: HFONT) -> i32 {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            right: self.px(width),
            ..RECT::default()
        };
        // SAFETY: our window; the DC is released below, `rect` is writable.
        unsafe {
            let dc = GetDC(Some(window));
            let old = SelectObject(dc, font.into());
            let flags = DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX;
            DrawTextW(dc, &mut text, &mut rect, flags);
            SelectObject(dc, old);
            ReleaseDC(Some(window), dc);
        }
        rect.bottom * 96 / self.dpi as i32 + 2
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        let f = &self.fonts;
        let objects = [
            HGDIOBJ::from(self.bg_brush),
            self.surface_brush.into(),
            f.normal.into(),
            f.bold.into(),
            f.small.into(),
            f.title.into(),
        ];
        for object in objects {
            // SAFETY: owned by this value and no longer selected anywhere.
            let _ = unsafe { DeleteObject(object) };
        }
    }
}

/// Whether Windows really gave `font` the face asked for.
fn has_face(font: HFONT, face: &str) -> bool {
    let mut name = [0u16; 32];
    // SAFETY: the screen DC is released below; the slice carries its length.
    let len = unsafe {
        let dc = GetDC(None);
        let old = SelectObject(dc, font.into());
        let len = GetTextFaceW(dc, Some(&mut name));
        SelectObject(dc, old);
        ReleaseDC(None, dc);
        len
    };
    let name = &name[..(len.max(1) as usize - 1).min(32)];
    String::from_utf16_lossy(name).eq_ignore_ascii_case(face)
}

/// `0x00RRGGBB`, as the pixel buffer wants it.
pub fn pixel(color: COLORREF) -> u32 {
    let v = color.0;
    ((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF)
}

/// Draws `rect` off screen and copies it to `dc` in one step: `shapes` fills
/// the pixels, then `words` writes on them. Both work from (0, 0).
pub fn buffered(
    dc: HDC,
    rect: &RECT,
    shapes: impl FnOnce(&mut Canvas, Area),
    words: impl FnOnce(HDC, RECT),
) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Negative: the first row is the top one.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: a complete header; `bits` is writable.
    let Ok(bitmap) =
        (unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) })
    else {
        return;
    };
    let len = w as usize * h as usize;
    if !bits.is_null() {
        // SAFETY: a new 32-bit section holds exactly w × h pixels and lives
        // until `bitmap` is deleted below; GDI has not drawn on it yet.
        let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u32>(), len) };
        let local = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        if let Some(mut canvas) = Canvas::new(pixels, w as usize, h as usize) {
            shapes(&mut canvas, Area::new(0.0, 0.0, w as f32, h as f32));
        }
        // SAFETY: a memory DC created, used and deleted here.
        unsafe {
            let memory = CreateCompatibleDC(Some(dc));
            let old = SelectObject(memory, bitmap.into());
            words(memory, local);
            let _ = BitBlt(dc, rect.left, rect.top, w, h, Some(memory), 0, 0, SRCCOPY);
            SelectObject(memory, old);
            let _ = DeleteDC(memory);
        }
    }
    // SAFETY: no longer selected anywhere.
    let _ = unsafe { DeleteObject(bitmap.into()) };
}

pub fn text(
    dc: HDC,
    value: &str,
    mut rect: RECT,
    font: HFONT,
    color: COLORREF,
    flags: DRAW_TEXT_FORMAT,
) {
    // DrawTextW reads the pointer of an empty slice, which points nowhere.
    if value.is_empty() {
        return;
    }
    let mut value: Vec<u16> = value.encode_utf16().collect();
    // SAFETY: a valid DC; the buffer is not modified without DT_MODIFYSTRING.
    unsafe {
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color);
        DrawTextW(dc, &mut value, &mut rect, flags | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}
