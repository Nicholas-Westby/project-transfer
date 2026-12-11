//! Anime's screentone: dots on a grid, in steps of tone, each step a
//! tile of one dot, a texel to a pixel.

use super::super::{cache, pixels};
use super::{INKED, LOOK, PERIOD, STEPS, faded};
use egui::{Color32, ColorImage, Painter, Rect, Shape, pos2};

/// Screentone over `r` from `from` on, to its right edge if `across`,
/// else to its foot, in `STEPS` steps of tone, each a tile of one dot the
/// size of its step, `color`, a texel to a pixel. Each step starts on the
/// dots' grid, so the dots run on unbroken from one to the next.
pub(super) fn tone(
    painter: &Painter,
    r: Rect,
    from: f32,
    across: bool,
    names: &[&'static str; STEPS],
    color: Color32,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let period = pixels::whole(PERIOD, ppp);
    let (start, end) = match across {
        true => (r.left(), r.right()),
        false => (r.top(), r.bottom()),
    };
    let grid = |v: f32| start + ((v - start) / period).floor() * period;
    let first = grid(from);
    let step = ((end - first) / STEPS as f32 / period).ceil().max(1.0) * period;
    let mut shapes = Vec::new();
    let mut a = first;
    for (k, name) in names.iter().enumerate() {
        // A step that would leave less than a period of tone after it
        // takes that in too: egui draws a pattern two pixels thin or less
        // as a line of its tint, and a sliver of dots is no step anyway.
        let b = if end - (a + step) < period {
            end
        } else {
            a + step
        };
        if b - a < period {
            break;
        }
        let place = match across {
            true => Rect::from_min_max(pos2(a, r.top()), pos2(b, r.bottom())),
            false => Rect::from_min_max(pos2(r.left(), a), pos2(r.right(), b)),
        };
        let size = (k + 1) as f32 / STEPS as f32;
        let tex = cache::texture(ctx, LOOK, name, |ppp| dot(ppp, size, color));
        shapes.push(cache::tile(painter, place, tex, r.min, Color32::WHITE));
        if b >= end {
            break;
        }
        a = b;
    }
    shapes
}

/// One dot of screentone in a tile a period across, `size` of the
/// largest, in whole pixels, its edge smoothed by how much of each texel
/// it covers.
pub(super) fn dot(ppp: f32, size: f32, color: Color32) -> ColorImage {
    let n = pixels::texels(PERIOD, ppp);
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    let centre = n as f32 / 2.0;
    let radius = centre * 0.86 * size.sqrt();
    let samples = 4;
    for y in 0..n {
        for x in 0..n {
            let mut inside = 0;
            for sy in 0..samples {
                for sx in 0..samples {
                    let px = x as f32 + (sx as f32 + 0.5) / samples as f32 - centre;
                    let py = y as f32 + (sy as f32 + 0.5) / samples as f32 - centre;
                    if px * px + py * py <= radius * radius {
                        inside += 1;
                    }
                }
            }
            let cover = inside as f32 / (samples * samples) as f32;
            image[(x, y)] = faded(color, cover * INKED);
        }
    }
    image
}
