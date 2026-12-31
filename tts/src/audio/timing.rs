//! Use the model's timing inside words and measure the edges of silence
//! in the recording. A duration from the model can include a whole pause.

use super::phrases::{self, Part};
use super::{FRAME, RATE, levels, master, threshold};
use crate::Word;
use anyhow::{Result, ensure};
use std::ops::Range;

const SECONDS: f32 = FRAME as f32 / RATE as f32;
/// Seconds of quiet between two sentences.
const PAUSE: f32 = 0.7;
/// Quiet before the first word and after the last. A tour goes from one step
/// straight to the next, so the two together are the rest between them: as
/// long as between two sentences, for the eye to find the new place. Some
/// speakers also swallow the first or last tenth of a second.
const LEAD: f32 = 0.1;
const TAIL: f32 = PAUSE - LEAD;

// Keep 15 ms around audible speech, then taper the outer 4 ms to avoid
// clicks. Cutting too close can shorten a soft consonant.
fn bounds(rms: &[f64], len: usize) -> Result<Range<usize>> {
    let floor = threshold(rms, -42.);
    ensure!(floor > 0., "The model returned silence");
    let first = rms.iter().position(|&v| v >= floor).unwrap();
    let last = rms.iter().rposition(|&v| v >= floor).unwrap();
    Ok(first.saturating_sub(3) * FRAME..len.min((last + 4) * FRAME))
}

fn taper(x: &mut [f32]) {
    let n = (4 * RATE / 1000).min(x.len() / 2);
    let last = x.len() - 1;
    for i in 0..n {
        let gain = i as f32 / (n - 1) as f32;
        x[i] *= gain;
        x[last - i] *= gain;
    }
}

/// Where a word is heard to begin, and how long it was quiet before.
#[derive(Clone, Copy)]
pub(super) struct Onset {
    pub at: f32,
    quiet: f32,
}

/// Match each start of sustained sound after 100 ms of quiet to the
/// nearest word. A short consonant release can precede a longer silence.
pub(super) fn onsets(rms: &[f64], words: &[Word], reach: f32) -> Vec<Option<Onset>> {
    let floor = threshold(rms, -30.);
    let mut found: Vec<Option<Onset>> = vec![None; words.len()];
    let mut quiet = 0;
    for (i, &level) in rms.iter().enumerate() {
        if level <= floor {
            quiet += 1;
            continue;
        }
        let sustained = quiet == i
            || (quiet >= 20
                && !rms[i..(i + 20).min(rms.len())]
                    .windows(4)
                    .any(|window| window.iter().all(|&v| v <= floor)));
        if quiet > 0 && sustained {
            let t = i as f32 * SECONDS;
            if let Some((j, word)) = words
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (a.s - t).abs().total_cmp(&(b.s - t).abs()))
            {
                let distance = (word.s - t).abs();
                if distance <= reach && found[j].is_none_or(|on| distance < (word.s - on.at).abs())
                {
                    found[j] = Some(Onset {
                        at: t,
                        quiet: quiet as f32 * SECONDS,
                    });
                }
            }
        }
        quiet = 0;
    }
    found
}

// Snapping a start in the middle of a phrase to a neighbouring sound can
// pull words apart. Only adjust the first word, those after punctuation and
// those after a pause too long to be part of a consonant. Before the first
// word nothing else sounds, however late the model has it.
fn snap(rms: &[f64], words: &mut [Word]) {
    for (i, onset) in onsets(rms, words, 0.25).into_iter().enumerate() {
        let Some(Onset { at: t, quiet }) = onset else {
            continue;
        };
        let far = i > 0 && t < words[i].s - 0.15;
        if far || t > words[i].s + 0.06 || t >= words[i].e {
            continue;
        }
        if i > 0 {
            let previous = &mut words[i - 1];
            let joined = phrases::goes_on(previous) && quiet < 0.2;
            if joined || t <= previous.s {
                continue;
            }
            previous.e = previous.e.min(t);
        }
        words[i].s = t;
    }
}

// Word ends can sit inside a pause. For the caption, stop highlighting
// when the voice falls quiet, leaving at least 20 ms on the word.
fn refine_ends(samples: &[f32], words: &mut [Word]) {
    let rms = levels(samples);
    let floor = threshold(&rms, -35.);
    for word in words {
        let start = (word.s / SECONDS).floor() as usize;
        let mut end = rms.len().min((word.e / SECONDS).ceil() as usize);
        while end > start && rms[end - 1] <= floor {
            end -= 1;
        }
        let actual = end as f32 * SECONDS;
        if end > start && actual < word.e - 0.03 {
            word.e = ms(actual.max(word.s + 0.02));
        }
    }
}

fn ms(seconds: f32) -> f32 {
    (seconds * 1000.).round() / 1000.
}

fn quiet(seconds: f32) -> usize {
    (seconds * RATE as f32).round() as usize
}

pub fn assemble(parts: Vec<Part>) -> Result<Part> {
    ensure!(!parts.is_empty(), "Give the narrator at least one sentence");
    let mut samples = vec![0.; quiet(LEAD)];
    let mut words = Vec::new();
    for (mut raw, mut local) in parts {
        ensure!(
            raw.iter().all(|v| v.is_finite() && v.abs() < 100.),
            "Invalid sample from speech model"
        );
        ensure!(!local.is_empty(), "Missing word times for a sentence");
        // Filter a copy to measure the boundaries, then master the whole
        // recording once. Use the sample cursor to avoid accumulating drift.
        let rms = levels(&master::clean(&raw));
        let range = bounds(&rms, raw.len())?;
        let offset = range.start as f32 / RATE as f32;
        let length = range.len() as f32 / RATE as f32;
        for w in &mut local {
            w.s = (w.s - offset).clamp(0., length);
            w.e = (w.e - offset).clamp(0., length);
        }
        snap(&rms[range.start / FRAME..range.end / FRAME], &mut local);
        raw.truncate(range.end);
        raw.drain(..range.start);
        phrases::tighten(&mut raw, &mut local);
        if !words.is_empty() {
            samples.resize(samples.len() + quiet(PAUSE), 0.);
        }
        let start = samples.len() as f32 / RATE as f32;
        for w in &mut local {
            w.s = ms(w.s + start);
            w.e = ms(w.e + start);
        }
        words.append(&mut local);
        taper(&mut raw);
        samples.append(&mut raw);
    }
    samples.resize(samples.len() + quiet(TAIL), 0.);
    let audio = master::master(&samples);
    refine_ends(&audio, &mut words);
    super::validate_times(audio.len(), &words)?;
    Ok((audio, words))
}
