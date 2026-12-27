// SPDX-License-Identifier: GPL-3.0-only
//! The Screenry mark without its tile, for the tray: a monitor with one half
//! of its screen lit. Everything sits on whole pixels. Pure code.
//!
//! The same geometry, on a tile, is in `tools/make_icon.py`.

use super::draw::{Area, Canvas};

/// How much of each pixel a shape covers, 0 to 255.
fn coverage(size: u32, paint: impl FnOnce(&mut Canvas)) -> Vec<u32> {
    let side = size as usize;
    let mut pixels = vec![0; side * side];
    if let Some(mut canvas) = Canvas::new(&mut pixels, side, side) {
        paint(&mut canvas);
    }
    pixels.iter().map(|p| p & 0xFF).collect()
}

/// `size` x `size` pixels as `0xAARRGGBB`, top row first. `light`: for a light
/// taskbar.
pub fn render(size: u32, light: bool) -> Vec<u32> {
    let side = size as f32;
    let at = |v: f32| (v * side / 16.0).round();
    let line = (side / 11.0).round().max(1.0);
    let gap = (side / 18.0).round().max(1.0);
    let radius = side / 9.0;
    let frame = Area::new(0.0, at(1.0), side, at(12.0));
    let hole = frame.inset(line);
    let lit = Area::new(
        hole.left + gap,
        hole.top + gap,
        (side / 2.0).floor(),
        hole.bottom - gap,
    );
    let middle = side / 2.0;
    let stem = (side / 12.0).round().max(1.0);
    let foot = Area::new(at(4.0), at(14.5), side - at(4.0), at(14.5) + line);
    let neck = Area::new(middle - stem, frame.bottom, middle + stem, foot.top);

    let body = coverage(size, |c| {
        c.outline(frame, radius, line, 0xFF);
        c.fill(neck, 0.0, 0xFF);
        c.fill(foot, line / 2.0, 0xFF);
    });
    let screen = coverage(size, |c| {
        c.fill(lit, (radius - line - gap).max(0.5), 0xFF);
    });
    let (body_color, lit_color) = match light {
        true => (0x1E2A2D, 0x0B7F8B),
        false => (0xF2F0EA, 0x6FD3DD),
    };
    body.into_iter()
        .zip(screen)
        .map(|(body, lit)| match lit > body {
            true => lit << 24 | lit_color,
            false => body << 24 | body_color,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_of_the_screen_is_lit_at_every_size() {
        for size in [16, 20, 24, 32, 40, 48] {
            let icon = render(size, false);
            let at = |x: f32, y: f32| {
                let (x, y) = ((x * size as f32) as u32, (y * size as f32) as u32);
                icon[(y * size + x) as usize]
            };
            assert_eq!(at(0.33, 0.4), 0xFF6F_D3DD, "lit, {size}");
            assert_eq!(at(0.7, 0.4) >> 24, 0, "dark half, {size}");
            assert_eq!(at(0.5, 0.8), 0xFFF2_F0EA, "neck, {size}");
            assert_eq!(at(0.0, 0.0) >> 24, 0, "outside, {size}");
        }
    }
}
