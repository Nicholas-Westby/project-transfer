//! Cartoon's scalloped edge under a sheet's title band, drawn into a
//! texture a pixel to a texel: a row of shallow arcs in a heavy ink line,
//! filled in the band's colour, meeting in points on the band's foot. As
//! a mesh, each arc's discs and their feathered edges came to more than
//! the rest of a frame's drawing together; as a texture it is a rectangle
//! or two, made once for each width and density.

use egui::{Color32, ColorImage};
use std::ops::Range;

/// How deep a scallop hangs below the band, in points.
pub const DEPTH: f32 = 6.0;

/// A row of `n` scallops across `width` pixels at `ppp` pixels to the
/// point, `w` pixels of ink round each, filled in `fill`.
pub struct Row {
    pub width: usize,
    pub n: usize,
    pub ppp: f32,
    pub w: f32,
    pub fill: Color32,
    pub ink: Color32,
}

impl Row {
    /// The image of the row's pixels `xs`, for a band whose foot is
    /// `above(w)` pixels down from the image's top. Above the foot it is
    /// the band's fill, where the ink of two arcs meets in a point. Each
    /// pixel is worked out from where it is in the whole row, so images of
    /// pixels side by side meet without a seam: a row wider than a texture
    /// may be goes in several.
    pub fn image(&self, xs: Range<usize>) -> ColorImage {
        let Row { n, ppp, w, .. } = *self;
        let above = above(w);
        let tall = (above + DEPTH * ppp + w).ceil() as usize + 1;
        let across = self.width as f32 / n as f32;
        let (half, deep) = (across / 2.0, DEPTH * ppp);
        // The circle through both ends of a scallop and its lowest point.
        let r = (half * half + deep * deep) / (2.0 * deep);
        let cy = deep - r;
        let mut out = ColorImage::filled([xs.len(), tall], Color32::TRANSPARENT);
        for y in 0..tall {
            let py = y as f32 + 0.5 - above;
            for x in xs.clone() {
                let px = x as f32 + 0.5;
                let at = ((px / across) as usize).min(n - 1);
                let mut ink_on = 0.0_f32;
                let mut fill_on: f32 = if py < 0.0 { 1.0 } else { 0.0 };
                for k in at.saturating_sub(1)..=(at + 1).min(n - 1) {
                    let cx = (k as f32 + 0.5) * across;
                    let (dx, dy) = (px - cx, py - cy);
                    let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                    // The arc is the part of the circle below the band's
                    // foot; past its ends, the ink rounds off round the
                    // points.
                    let on_arc = cy + r * dy / d >= 0.0;
                    let from = if on_arc {
                        (d - r).abs()
                    } else {
                        let end = |ex: f32| ((px - ex).powi(2) + py * py).sqrt();
                        end(cx - half).min(end(cx + half))
                    };
                    ink_on = ink_on.max((w / 2.0 + 0.5 - from).clamp(0.0, 1.0));
                    if py >= 0.0 {
                        fill_on = fill_on.max((r - d + 0.5).clamp(0.0, 1.0));
                    }
                }
                out[(x - xs.start, y)] = mix(self.ink, ink_on, self.fill, fill_on);
            }
        }
        out
    }
}

/// `ink` at `a` over `fill` at `b`, premultiplied.
fn mix(ink: Color32, a: f32, fill: Color32, b: f32) -> Color32 {
    let ch = |i: u8, f: u8| (f32::from(i) * a + f32::from(f) * b * (1.0 - a)).round() as u8;
    Color32::from_rgba_premultiplied(
        ch(ink.r(), fill.r()),
        ch(ink.g(), fill.g()),
        ch(ink.b(), fill.b()),
        ch(255, 255),
    )
}

/// How far down from the image's top the band's foot is, in pixels.
pub fn above(w: f32) -> f32 {
    w.ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_made_in_pieces_is_the_row_made_whole() {
        let row = Row {
            width: 301,
            n: 7,
            ppp: 1.5,
            w: 3.0,
            fill: Color32::from_rgb(255, 168, 204),
            ink: Color32::BLACK,
        };
        let whole = row.image(0..301);
        for cut in [1, 120, 150, 300] {
            let (left, right) = (row.image(0..cut), row.image(cut..301));
            for y in 0..whole.height() {
                for x in 0..301 {
                    let piece = if x < cut {
                        left[(x, y)]
                    } else {
                        right[(x - cut, y)]
                    };
                    assert_eq!(piece, whole[(x, y)], "cut at {cut}, pixel {x}, {y}");
                }
            }
        }
    }
}
