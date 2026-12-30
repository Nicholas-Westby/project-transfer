//! What differs between two pictures: whether anything does, how much of
//! them, and where.

use super::heat::Heat;
use super::places::{Place, Squares};
use super::shrink::smaller;
use super::{Copies, Picture};
use egui::{Color32, ColorImage};
use std::borrow::Cow;
use std::time::Instant;

/// How far apart two colours have to be for anyone to see it, black from
/// white being 1: about five steps of grey in 255. A JPEG saved again is
/// mostly off by less.
const SEEN: f32 = 0.02;
/// From here on a difference is as strong as they show.
const STRONG: f32 = 0.5;
/// Two pictures whose sizes are closer than this aren't one of them made
/// smaller: one has a few rows or columns more.
const ANOTHER_SIZE: f64 = 1.05;

/// Whether two pictures differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every pixel is the same.
    Same,
    /// Some aren't, and nobody could tell.
    Alike,
    Differ,
}

/// How two pictures were laid over each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// They are equally large.
    Same,
    /// They have the same proportions: the larger was made as small as the
    /// other.
    Scaled,
    /// They don't: both start at the top left, and what only one of them
    /// covers differs.
    Corner,
}

/// What differs between two pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Compared {
    pub verdict: Verdict,
    pub fit: Fit,
    /// How large what the two were laid on is, in the pixels that `places`
    /// are in, and how much of it each covers.
    pub size: [usize; 2],
    pub covers: [[usize; 2]; 2],
    /// How much of what they cover differs, from 0 to 1.
    pub share: f32,
    /// Where, from the top down. None where all that differs is faint and
    /// scattered.
    pub places: Vec<Place>,
    /// The first of the two, dimmed, with what differs over it.
    pub heat: Copies,
}

/// Compares two pictures, which can take a moment for large ones: `by` is
/// when to give up, and then there is no answer.
pub fn compare(first: &Picture, second: &Picture, by: Instant) -> Option<Compared> {
    let (fit, covers) = laid(first, second);
    let [a, b] = [(first, covers[0]), (second, covers[1])].map(|(p, size)| made(p, size));
    let size = [0, 1].map(|i| covers[0][i].max(covers[1][i]));
    let (mut squares, mut heat) = (Squares::new(size), Heat::new(size));
    let (mut covered, mut differ, mut equal) = (0, 0, true);
    for y in 0..size[1] {
        if Instant::now() > by {
            return None;
        }
        let (left, right) = (row(&a, y), row(&b, y));
        let wide = left.len().max(right.len());
        covered += wide;
        // Most rows of a picture that was changed a little.
        if left == right {
            continue;
        }
        equal = false;
        for x in 0..wide {
            let much = match (left.get(x), right.get(x)) {
                (Some(l), Some(r)) => apart(*l, *r),
                _ => 1.0,
            };
            if much > SEEN {
                differ += 1;
                let strong = ((much - SEEN) / (STRONG - SEEN)).min(1.0);
                squares.mark(x, y, strong);
                // Half as strong still looks it: the eye makes most of the
                // small ones.
                heat.mark(x, y, strong.sqrt());
            }
        }
    }
    // Two stills say nothing of the rest of their files, nor do the first
    // frames of two that move, yet they can be the same themselves.
    let stills = !(first.whole() && second.whole());
    let same = first.same_as(second) || stills && equal;
    Some(Compared {
        verdict: match (same, differ) {
            (true, _) => Verdict::Same,
            (false, 0) => Verdict::Alike,
            _ => Verdict::Differ,
        },
        fit,
        size,
        covers,
        share: differ as f32 / covered.max(1) as f32,
        places: squares.places(fit),
        heat: heat.over(&a, &b),
    })
}

/// How the two are laid over each other, and how large each is then.
fn laid(first: &Picture, second: &Picture) -> (Fit, [[usize; 2]; 2]) {
    let shown = [first, second].map(|p| p.pixels.largest().resolution());
    let full = match first.size.is_some() == second.size.is_some() {
        true => [first, second].map(Picture::sides),
        // How large one is isn't known, so only what is here compares.
        false => shown,
    };
    let fit = match (full[0] == full[1], proportional(full)) {
        (true, _) => Fit::Same,
        (_, true) => Fit::Scaled,
        _ => Fit::Corner,
    };
    if fit != Fit::Corner {
        // As large as the smaller of them, which is the one that shows
        // smaller too.
        let least = [0, 1].map(|i| shown[0][i].min(shown[1][i]));
        return (fit, [least; 2]);
    }
    // One may have been made smaller to show, and then both are, or a line
    // of one would lie beside its place in the other. They are by as much
    // each way: a narrow one of whole pixels isn't quite as narrow as it is
    // short, which is many rows at the end of a long page.
    let scale = |i: usize| {
        let longer = usize::from(full[i][1] > full[i][0]);
        shown[i][longer] as f64 / full[i][longer] as f64
    };
    let least = usize::from(scale(1) < scale(0));
    let covers = [0, 1].map(|i| match i == least {
        true => shown[i],
        false => [0, 1].map(|way| {
            let part = shown[least][way] as f64 / full[least][way] as f64;
            let made = (full[i][way] as f64 * part).round() as usize;
            made.clamp(1, shown[i][way])
        }),
    });
    (fit, covers)
}

/// Whether one of two sizes is the other made smaller, down to a pixel lost
/// or won in the rounding.
fn proportional(sizes: [[usize; 2]; 2]) -> bool {
    let [a, b] = sizes.map(|size| size.map(|side| side as f64));
    let (large, small) = if a[0] > b[0] { (a, b) } else { (b, a) };
    let high = large[1] * small[0] / large[0];
    let off = 1.0 + 0.5 * (small[1] / small[0]).max(1.0);
    large[0] / small[0] >= ANOTHER_SIZE && (high - small[1]).abs() <= off
}

/// The picture as large as `size`, which is no larger than it is.
fn made(p: &Picture, size: [usize; 2]) -> Cow<'_, ColorImage> {
    let largest = p.pixels.largest();
    match largest.resolution() == size {
        true => Cow::Borrowed(largest),
        false => Cow::Owned(smaller(largest, size)),
    }
}

/// Row `y`, or none of it past its last.
fn row(image: &ColorImage, y: usize) -> &[Color32] {
    let wide = image.width();
    image
        .pixels()
        .get(y * wide..(y + 1) * wide)
        .unwrap_or_default()
}

/// How far apart two colours look, from 0 to 1 for black and white: by
/// light more than by hue, as eyes do, after Kotsarenko and Ramos,
/// "Measuring perceived color difference using YIQ". Colours that let
/// through what is behind them are as far apart as on the ground that tells
/// them best, black or white.
fn apart(a: Color32, b: Color32) -> f32 {
    if a == b {
        return 0.0;
    }
    let on = |ground: f32| {
        let over = |p: Color32, i: usize| f32::from(p[i]) + (255 - p.a()) as f32 * ground;
        let [r, g, b] = [0, 1, 2].map(|i| over(a, i) - over(b, i));
        let y = 0.298_895 * r + 0.586_622 * g + 0.114_482 * b;
        let i = 0.595_978 * r - 0.274_176 * g - 0.321_802 * b;
        let q = 0.211_470 * r - 0.522_617 * g + 0.311_147 * b;
        ((0.5053 * y * y + 0.299 * i * i + 0.1957 * q * q) / 35_215.0).sqrt()
    };
    match a.is_opaque() && b.is_opaque() {
        true => on(0.0),
        false => on(0.0).max(on(1.0)),
    }
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
