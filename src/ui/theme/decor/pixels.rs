//! Lengths on the pixel grid. A thin line or a repeating pattern laid out
//! in points lands between pixels at 1.25x and 1.5x and turns to blur or
//! moire, so the drawing lays those out in whole physical pixels, one at
//! least, at whatever density the window has (the text size multiplies
//! it). What should grow with the interface (a glow, an outline's weight,
//! a ledge) stays in points.

use egui::{Pos2, Rect, Vec2};

/// One physical pixel, in points.
pub fn px(ppp: f32) -> f32 {
    1.0 / ppp
}

/// `v` points moved onto the nearest pixel boundary.
pub fn snap(v: f32, ppp: f32) -> f32 {
    (v * ppp).round() / ppp
}

/// `r` with each edge on the nearest pixel boundary.
pub fn snap_rect(r: Rect, ppp: f32) -> Rect {
    let p = |p: Pos2| Pos2::new(snap(p.x, ppp), snap(p.y, ppp));
    Rect::from_min_max(p(r.min), p(r.max))
}

/// About `pt` points as a whole number of physical pixels, one at least,
/// in points: a pattern's period, a hairline's width.
pub fn whole(pt: f32, ppp: f32) -> f32 {
    texels(pt, ppp) as f32 / ppp
}

/// About `pt` points in whole physical pixels, one at least.
pub fn texels(pt: f32, ppp: f32) -> usize {
    (pt * ppp).round().max(1.0) as usize
}

/// A pattern's tile, `pt` points each way, in whole pixels.
pub fn tile(pt: Vec2, ppp: f32) -> [usize; 2] {
    [texels(pt.x, ppp), texels(pt.y, ppp)]
}
