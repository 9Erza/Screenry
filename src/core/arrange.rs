// SPDX-License-Identifier: GPL-3.0-only
//! Where monitors stand on the desktop: no gaps, no overlaps, the main one at
//! (0, 0), as Windows wants it.

use super::display::Monitor;

/// With the magnet, edges and middles closer than this (desktop pixels) line up.
const SNAP: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// A common piece of an edge, nothing more.
    fn touches(&self, o: &Self) -> bool {
        let across = |a: i32, al: i32, b: i32, bl: i32| a < b + bl && b < a + al;
        let side =
            (self.x + self.w == o.x || o.x + o.w == self.x) && across(self.y, self.h, o.y, o.h);
        let level =
            (self.y + self.h == o.y || o.y + o.h == self.y) && across(self.x, self.w, o.x, o.w);
        side || level
    }

    fn overlaps(&self, o: &Self) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// `at`, moved onto the closest of `marks` when that one is close.
fn align(at: i32, marks: impl Iterator<Item = i32>) -> i32 {
    marks
        .filter(|to| (at - to).abs() <= SNAP)
        .min_by_key(|to| (at - to).abs())
        .unwrap_or(at)
}

/// The free place next to one of `fixed` that is closest to `moved`.
fn place(fixed: &[Rect], moved: Rect, magnet: bool) -> Rect {
    // Edges and middles of all the others line up, also of a neighbour's
    // neighbour.
    let line = |at, size, side: fn(&Rect) -> (i32, i32)| {
        let marks = fixed.iter().flat_map(move |g| {
            let (start, slack) = (side(g).0, side(g).1 - size);
            [start, start + slack, start + slack / 2]
        });
        if magnet { align(at, marks) } else { at }
    };
    let sides = fixed.iter().flat_map(|f| {
        // Touching needs at least one common pixel along the side.
        let inside_y = |y: i32| y.clamp(f.y - moved.h + 1, f.y + f.h - 1);
        let inside_x = |x: i32| x.clamp(f.x - moved.w + 1, f.x + f.w - 1);
        let y = line(inside_y(moved.y), moved.h, |g| (g.y, g.h));
        let x = line(inside_x(moved.x), moved.w, |g| (g.x, g.w));
        // Lined up with another one it may no longer touch this one.
        let beside = (y == inside_y(y)).then_some([(f.x - moved.w, y), (f.x + f.w, y)]);
        let below = (x == inside_x(x)).then_some([(x, f.y - moved.h), (x, f.y + f.h)]);
        beside.into_iter().chain(below).flatten()
    });
    let far = |(x, y): &(i32, i32)| {
        let (dx, dy) = (i64::from(x - moved.x), i64::from(y - moved.y));
        dx * dx + dy * dy
    };
    let right = fixed.iter().map(|f| f.x + f.w).max().unwrap_or(moved.x);
    let (x, y) = sides
        .filter(|&(x, y)| !fixed.iter().any(|f| Rect { x, y, ..moved }.overlaps(f)))
        .min_by_key(far)
        .unwrap_or((right, moved.y));
    Rect { x, y, ..moved }
}

/// Places the monitors that are on, one after the other: `last` (the one just
/// dragged) after all others, the others outwards from `main`. With `magnet`
/// the dragged one also lines up with edges, corners and middles.
pub fn settle(monitors: &mut [Monitor], main: usize, last: Option<usize>, magnet: bool) {
    let rect = |m: &Monitor| {
        m.mode.map(|m| Rect {
            x: m.x,
            y: m.y,
            w: m.width as i32,
            h: m.height as i32,
        })
    };
    let Some(center) = monitors.get(main).and_then(rect) else {
        return;
    };
    let mut order: Vec<(usize, Rect)> = monitors
        .iter()
        .enumerate()
        .filter_map(|(n, m)| Some((n, rect(m)?)))
        .collect();
    order.sort_by_key(|&(n, r)| {
        let (dx, dy) = (i64::from(r.x - center.x), i64::from(r.y - center.y));
        (Some(n) == last, n != main, dx * dx + dy * dy)
    });
    let mut done: Vec<(usize, Rect)> = Vec::new();
    for (n, r) in order {
        let fixed: Vec<Rect> = done.iter().map(|d| d.1).collect();
        // Only the dragged one moves while it already stands well, so that a
        // layout made in Windows stays to the pixel.
        let fine = Some(n) != last
            && fixed.iter().any(|f| f.touches(&r))
            && !fixed.iter().any(|f| f.overlaps(&r));
        let r = if fixed.is_empty() || fine {
            r
        } else {
            place(&fixed, r, magnet)
        };
        done.push((n, r));
    }
    let origin = done
        .iter()
        .find(|d| d.0 == main)
        .map_or((0, 0), |d| (d.1.x, d.1.y));
    for (n, r) in done {
        if let Some(mode) = &mut monitors[n].mode {
            (mode.x, mode.y) = (r.x - origin.0, r.y - origin.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::monitor;
    use super::*;

    fn places(monitors: &[Monitor]) -> Vec<(i32, i32)> {
        monitors
            .iter()
            .filter_map(|m| Some((m.mode?.x, m.mode?.y)))
            .collect()
    }

    fn three(a: (i32, i32), b: (i32, i32), c: (i32, i32)) -> Vec<Monitor> {
        [a, b, c]
            .into_iter()
            .zip(1..)
            .map(|(at, n)| monitor(n, "A", None, Some(at)))
            .collect()
    }

    #[test]
    fn a_touching_layout_stays() {
        let mut m = three((0, 0), (0, -1080), (1920, -1));
        settle(&mut m, 0, None, false);
        assert_eq!(places(&m), [(0, 0), (0, -1080), (1920, -1)]);
    }

    #[test]
    fn a_dragged_monitor_snaps_beside_the_others() {
        // Dropped far to the left, nearly level: flush and aligned.
        let mut m = three((0, 0), (1920, 0), (-2500, 40));
        settle(&mut m, 0, Some(2), true);
        assert_eq!(places(&m), [(0, 0), (1920, 0), (-1920, 0)]);
        // Without the magnet it only closes the gap.
        let mut m = three((0, 0), (1920, 0), (-2500, 40));
        settle(&mut m, 0, Some(2), false);
        assert_eq!(places(&m)[2], (-1920, 40));
        // Dropped on top of another one.
        let mut m = three((0, 0), (1920, 0), (100, 900));
        settle(&mut m, 0, Some(2), true);
        assert_eq!(places(&m)[2], (0, 1080));
    }

    #[test]
    fn the_main_monitor_is_at_zero_and_gaps_close() {
        let mut m = three((0, 0), (1920, 0), (3840, 0));
        m[1].mode = None;
        settle(&mut m, 2, None, false);
        assert_eq!(places(&m), [(-1920, 0), (0, 0)]);
    }
}
