//! Let the voice hear what comes next, then cut in real silence so that
//! every pause between sentences is the same. Never cut inside a word.
use super::{FRAME, RATE, levels, master};
use crate::Word;

pub type Part = (Vec<f32>, Vec<Word>);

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
