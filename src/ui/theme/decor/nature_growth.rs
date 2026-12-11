//! Nature's patterns, a texel a point and smoothed: the wood's grain, the
//! moss along an edge and a fern frond.

use super::super::brush::{hash, seed};
use super::{FERN, FERNED, FROND, GRAIN, GRAIN_TILE, GRAINED, MOSS, MOSS_DEEP, MOSS_TILE, faded};
use egui::{Color32, ColorImage, Pos2, Vec2, pos2, vec2};
use std::f32::consts::TAU;

/// A distance along an axis that wraps every `n`.
fn wrapped(d: f32, n: f32) -> f32 {
    let d = d.rem_euclid(n);
    d.min(n - d)
}

/// Wood grain: lines that wave along the tile, each wave a whole number
/// of times across it, so it wraps without a seam, over broad bands of
/// early and late wood. A texel a point, smoothed.
pub(super) fn grain() -> ColorImage {
    let [w, h] = GRAIN_TILE;
    let mut alpha = vec![0.0_f32; w * h];
    for y in 0..h {
        let band = 0.25 * (0.5 + 0.5 * (TAU * 2.0 * y as f32 / h as f32 + 0.8).sin());
        for x in 0..w {
            alpha[y * w + x] = band;
        }
    }
    for i in 0..10u64 {
        let k = |n: u64| hash(seed(&[i, n, 61]));
        let base = (i as f32 + k(1) * 0.6) * h as f32 / 10.0;
        let waves = 1.0 + (k(2) * 3.0).floor();
        let amp = 1.5 + k(3) * 3.0;
        let phase = k(4) * TAU;
        let strength = 0.5 + 0.5 * k(5);
        let width = 0.6 + k(6) * 0.9;
        for x in 0..w {
            let t = x as f32 / w as f32;
            let line = base + amp * (TAU * waves * t + phase).sin();
            for y in 0..h {
                let d = wrapped(y as f32 + 0.5 - line, h as f32) / width;
                let a = strength * (-d * d).exp();
                let at = &mut alpha[y * w + x];
                *at = at.max(a);
            }
        }
    }
    let mut image = ColorImage::filled([w, h], Color32::TRANSPARENT);
    for (i, a) in alpha.into_iter().enumerate() {
        image[(i % w, i / w)] = faded(GRAIN, GRAINED * a.min(1.0));
    }
    image
}

/// Moss along an edge, deeper where it meets the edge and soft at its
/// tips, growing up from the foot of the tile if `up`, else hanging from
/// its top. Its height waves a whole number of times across the tile.
pub(super) fn moss(up: bool) -> ColorImage {
    let [w, h] = MOSS_TILE;
    let mut image = ColorImage::filled([w, h], Color32::TRANSPARENT);
    for x in 0..w {
        let t = x as f32 / w as f32;
        let tall = 3.2
            + 1.3 * (TAU * 3.0 * t + 0.7).sin()
            + 0.8 * (TAU * 7.0 * t + 2.1).sin()
            + 0.5 * (TAU * 13.0 * t).sin();
        let tall = tall.clamp(1.0, h as f32 - 1.0);
        for y in 0..h {
            let from_edge = if up { h - 1 - y } else { y } as f32 + 0.5;
            let cover = (tall - from_edge + 0.5).clamp(0.0, 1.0);
            let deep = (from_edge / tall).clamp(0.0, 1.0);
            let c = super::super::super::mix(MOSS_DEEP, MOSS, deep);
            image[(x, y)] = faded(c, cover);
        }
    }
    image
}

/// A fern frond: a curving stem from the tile's foot left to its top
/// right, with leaflets on either side in turn, smaller toward the tip;
/// hanging from the top right instead, if `hanging`. Each texel takes the
/// most of what covers it, so where leaflets meet they are no stronger.
pub(super) fn frond(hanging: bool) -> ColorImage {
    let [w, h] = FROND;
    let mut alpha = vec![0.0_f32; w * h];
    let (base, bend, tip) = (pos2(14.0, 226.0), pos2(40.0, 90.0), pos2(132.0, 14.0));
    let stem = |t: f32| {
        let u = 1.0 - t;
        pos2(
            u * u * base.x + 2.0 * u * t * bend.x + t * t * tip.x,
            u * u * base.y + 2.0 * u * t * bend.y + t * t * tip.y,
        )
    };
    let mut cover = |a: Pos2, b: Pos2, half: &dyn Fn(f32) -> f32| {
        let along = b - a;
        let long = along.length();
        let dir = along / long;
        let most = 6.0;
        let lo = a.min(b) - Vec2::splat(most);
        let hi = a.max(b) + Vec2::splat(most);
        for y in (lo.y.max(0.0) as usize)..(hi.y.min(h as f32 - 1.0) as usize + 1) {
            for x in (lo.x.max(0.0) as usize)..(hi.x.min(w as f32 - 1.0) as usize + 1) {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5) - a;
                let s = (p.x * dir.x + p.y * dir.y).clamp(0.0, long);
                let off = (p - dir * s).length();
                let c = (half(s / long) - off + 0.5).clamp(0.0, 1.0);
                let at = &mut alpha[y * w + x];
                *at = at.max(c);
            }
        }
    };
    let steps = 40;
    for i in 0..steps {
        let (t0, t1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        cover(stem(t0), stem(t1), &|_| 1.1 - 0.5 * t0);
    }
    let leaflets = 24;
    for i in 0..leaflets {
        let t = 0.06 + 0.88 * i as f32 / leaflets as f32;
        let at = stem(t);
        let ahead = stem((t + 0.01).min(1.0)) - at;
        let d = ahead.normalized();
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        // Out from the stem, leaning toward the tip.
        let out = (vec2(-d.y, d.x) * side * 0.8 + d * 0.6).normalized();
        let long = 38.0 * (1.0 - t).powf(0.8) + 5.0;
        let wide = 5.4 * (1.0 - t * 0.65);
        cover(at, at + out * long, &|s: f32| {
            wide * (std::f32::consts::PI * s).sin().powf(0.7)
        });
    }
    let mut image = ColorImage::filled([w, h], Color32::TRANSPARENT);
    for (i, a) in alpha.into_iter().enumerate() {
        let (x, y) = (i % w, i / w);
        let at = if hanging {
            (w - 1 - x, h - 1 - y)
        } else {
            (x, y)
        };
        // New growth at the tip is lighter than the older leaves.
        let spring = 1.0 - y as f32 / h as f32;
        let leaf = super::super::super::mix(FERN, MOSS, 0.7 * spring);
        image[at] = faded(leaf, FERNED * a);
    }
    image
}
