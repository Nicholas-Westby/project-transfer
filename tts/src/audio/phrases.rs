//! Let the voice hear what comes next, then cut in real silence so that
//! every pause between sentences is the same and none is inside a phrase.
//! Never cut inside a word.
use super::{FRAME, RATE, levels, master, threshold};
use crate::Word;
use std::ops::Range;

pub type Part = (Vec<f32>, Vec<Word>);

/// The most quiet that stays inside a phrase: what it takes to say a "k" or
/// a "p" slowly.
const HOLD: usize = RATE / 10 / FRAME;

/// Whether the text goes on after a word without a comma or a full stop.
pub(super) fn goes_on(word: &Word) -> bool {
    word.w.ends_with(char::is_alphanumeric)
}

/// The longest quiet between two words, by the levels of the recording.
pub(super) fn quiet(rms: &[f64], before: &Word, after: &Word) -> Range<usize> {
    let floor = threshold(rms, -35.);
    let middle = |w: &Word| ((w.s + w.e) / 2. * RATE as f32) as usize / FRAME;
    let (mut from, mut best) = (middle(before), 0..0);
    let until = middle(after).min(rms.len());
    for (at, &level) in rms.iter().enumerate().take(until).skip(from) {
        if level > floor {
            from = at + 1;
        } else if at + 1 - from > best.len() {
            best = from..at + 1;
        }
    }
    best
}

/// The model takes a breath wherever a phrase seems long to it, which sounds
/// as if it had lost its place. Cuts each short, the later words follow.
pub(super) fn tighten(samples: &mut Vec<f32>, words: &mut [Word]) {
    let rms = levels(&master::clean(samples));
    // From the end, so that what is still to be cut is where it was.
    for i in (1..words.len()).rev() {
        if !goes_on(&words[i - 1]) {
            continue;
        }
        let quiet = quiet(&rms, &words[i - 1], &words[i]);
        if quiet.len() <= HOLD {
            continue;
        }
        // Half of what stays is the end of one word, half the start of the
        // next.
        let from = (quiet.start + HOLD / 2) * FRAME;
        let to = (quiet.end - HOLD / 2) * FRAME;
        for k in 0..FRAME {
            let fade = k as f32 / FRAME as f32;
            let at = from - FRAME + k;
            samples[at] = samples[at] * (1. - fade) + samples[to - FRAME + k] * fade;
        }
        samples.drain(from..to);
        let (from, to) = (from as f32 / RATE as f32, to as f32 / RATE as f32);
        for t in words[i - 1..].iter_mut().flat_map(|w| [&mut w.s, &mut w.e]) {
            *t = if *t < to {
                t.min(from)
            } else {
                *t - (to - from)
            };
        }
    }
}

fn middle(quiet: &[bool], before: &Word, after: &Word) -> Option<usize> {
    let frames = |t: f32| (t * RATE as f32 / FRAME as f32) as usize;
    let from = frames(before.e - 0.08);
    let to = (frames(after.s + 0.05) + 1).min(quiet.len());
    let (mut run, mut best, mut end) = (0, 0, 0);
    for (i, &silent) in quiet.iter().enumerate().take(to).skip(from) {
        run = if silent { run + 1 } else { 0 };
        if run > best {
            best = run;
            end = i + 1;
        }
    }
    if best == 0 {
        return None;
    }
    let mut start = end - best;
    while start > 0 && quiet[start - 1] {
        start -= 1;
    }
    while end < quiet.len() && quiet[end] {
        end += 1;
    }
    // Thirty milliseconds leaves room for the fades on both sides.
    if end - start < 6 || start <= frames(before.s) || end >= frames(after.e) {
        return None;
    }
    Some((start + end) * FRAME / 2)
}

/// One part for each sentence, given by its count of words.
pub fn split(samples: &[f32], words: &[Word], sentences: &[usize]) -> Option<Vec<Part>> {
    let rms = levels(&master::clean(samples));
    let floor = rms.iter().copied().fold(0., f64::max) * 0.01;
    let quiet = rms.iter().map(|&v| v < floor).collect::<Vec<_>>();
    let (mut start, mut first) = (0, 0);
    let mut pieces = Vec::new();
    for &len in sentences {
        let next = first + len;
        let end = if next == words.len() {
            samples.len()
        } else {
            middle(&quiet, &words[next - 1], &words[next])?
        };
        let mut local = words[first..next].to_vec();
        for w in &mut local {
            w.s -= start as f32 / RATE as f32;
            w.e -= start as f32 / RATE as f32;
        }
        pieces.push((samples[start..end].to_vec(), local));
        first = next;
        start = end;
    }
    Some(pieces)
}

#[test]
fn a_short_break_inside_a_sound_is_not_a_place_to_split() {
    let a = Word {
        w: "Ready.".into(),
        s: 0.1,
        e: 0.3,
    };
    let b = Word {
        w: "Next.".into(),
        s: 0.5,
        e: 0.8,
    };
    let mut quiet = [false; 200];
    quiet[65..69].fill(true);
    assert_eq!(middle(&quiet, &a, &b), None);
    quiet[70..90].fill(true);
    assert_eq!(middle(&quiet, &a, &b), Some(80 * FRAME));
}
