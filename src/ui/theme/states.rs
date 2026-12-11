//! The fills a control takes under the pointer, pressed (and focused, which
//! egui draws alike) and open. Each stands a clear step from the fill at
//! rest and from the others, so no two states look the same, and every
//! text drawn on them keeps 4.5:1.

use super::Paint;
use super::contrast::{fill, luminance, ratio, toward};
use egui::Color32;
use std::cell::RefCell;
use std::collections::HashMap;

/// How far apart, as a contrast ratio, a control's fills stand where the
/// texts on them leave room: a step the eye sees.
pub const APART: f64 = 1.07;

/// A framed control's fills under the pointer, pressed and open, from its
/// fill at `rest`: toward the ink first, at most `most` of the way, and
/// the other way, toward black or white, where its text only gains.
pub fn control(rest: Color32, ink: Color32, most: f32, texts: &[Color32]) -> [Color32; 3] {
    let away = (away(ink, rest), 1.0);
    match spread(rest, [(ink, most), away], texts, 3)[..] {
        [hover, press, open] => [hover, press, open],
        _ => [rest; 3],
    }
}

/// A row's fills under the pointer and pressed, as `control`'s.
pub fn row(rest: Color32, ink: Color32, most: f32, texts: &[Color32]) -> [Color32; 2] {
    let away = (away(ink, rest), 1.0);
    match spread(rest, [(ink, most), away], texts, 2)[..] {
        [hover, press] => [hover, press],
        _ => [rest; 2],
    }
}

thread_local! {
    static PAINTED: RefCell<HashMap<(Color32, Color32), [Color32; 2]>> = RefCell::default();
}

/// A filled button's fills under the pointer and pressed: a shade further
/// from its text first, where the text only gains, and toward it where
/// there is no room that way, as a white or a black fill has none. Kept,
/// as buttons ask each frame.
pub fn of(paint: Paint) -> [Color32; 2] {
    let key = (paint.fill, paint.text);
    let made = PAINTED.with(|m| m.borrow().get(&key).copied());
    made.unwrap_or_else(|| {
        let ways = [(away(paint.text, paint.fill), 0.24), (paint.text, 0.24)];
        let [hover, press] = match spread(paint.fill, ways, &[paint.text], 2)[..] {
            [hover, press] => [hover, press],
            _ => [paint.fill; 2],
        };
        PAINTED.with(|m| m.borrow_mut().insert(key, [hover, press]));
        [hover, press]
    })
}

/// Black beside a text lighter than `fill`, else white.
fn away(text: Color32, fill: Color32) -> Color32 {
    if luminance(text) > luminance(fill) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// `n` fills for `rest`'s states: under the pointer, pressed, and open if
/// `n` is 3. Each of `ways` is a colour to move toward and how far at
/// most, and goes only as far as every one of `texts` keeps 4.5:1. The
/// states take steps the first way where it has room for steps of
/// `APART`: two (under the pointer, then pressed further), else one, else
/// all of them; the rest go the other way. Failing that, whichever split
/// gives the largest step. Under the pointer is the first step the first
/// way it goes, pressed the furthest, open what is left.
fn spread(rest: Color32, ways: [(Color32, f32); 2], texts: &[Color32], n: usize) -> Vec<Color32> {
    let [first, other] = ways.map(|(to, most)| fill(rest, to, most, texts));
    let (u, d) = (ratio(rest, first), ratio(rest, other));
    let step = |k: usize| {
        let each = |room: f64, steps: usize| match steps {
            0 => f64::INFINITY,
            s => room.powf(1.0 / s as f64),
        };
        each(u, k).min(each(d, n - k))
    };
    let splits: &[usize] = if n == 3 { &[2, 1, 3, 0] } else { &[2, 1, 0] };
    let widest = splits
        .iter()
        .copied()
        .max_by(|a, b| step(*a).total_cmp(&step(*b)));
    let k = splits
        .iter()
        .copied()
        .find(|k| step(*k) >= APART)
        .or(widest)
        .unwrap_or(1);
    let s = step(k);
    let ahead = steps(rest, first, s, k);
    let back = steps(rest, other, s, n - k);
    let near = if k > 0 { &ahead } else { &back };
    let far = if k >= 2 { &ahead } else { &back };
    let (Some(hover), Some(press)) = (near.first().copied(), far.last().copied()) else {
        return vec![rest; n];
    };
    let mut out = vec![hover, press];
    if n == 3 {
        let left = ahead.iter().chain(&back).copied();
        out.extend(left.filter(|c| *c != hover && *c != press).take(1));
    }
    out.resize(n, press);
    out
}

/// `n` fills from `from` toward `to`, each `step` from the one before, or
/// `to` where the room runs out.
fn steps(from: Color32, to: Color32, step: f64, n: usize) -> Vec<Color32> {
    let mut at = from;
    (0..n)
        .map(|_| {
            at = toward(at, to, 0.0, step, &[at]);
            at
        })
        .collect()
}
