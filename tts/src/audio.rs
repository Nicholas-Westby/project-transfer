//! A preview has a fixed format, the one the speech model gives, so that
//! nothing is converted before a step is packed. Keep all level and timing
//! work here.

mod master;
pub mod phrases;
mod timing;

use crate::Word;
use anyhow::{Context, Result, ensure};
use std::f64::consts::PI;
use std::fmt;
pub use timing::assemble;

pub const RATE: usize = 24_000;
const FRAME: usize = RATE / 200; // 5 ms
const HEADER: usize = 44;
/// Seconds that may pass between two words that no punctuation parts.
const BREAK: f32 = 0.15;

fn levels(x: &[f32]) -> Vec<f64> {
    x.as_chunks::<FRAME>()
        .0
        .iter()
        .map(|frame| {
            let energy = frame.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
            (energy / FRAME as f64).sqrt()
        })
        .collect()
}

fn threshold(rms: &[f64], db: f64) -> f64 {
    rms.iter().copied().fold(0., f64::max) * 10_f64.powf(db / 20.)
}

fn header(samples: usize) -> [u8; HEADER] {
    let bytes = (2 * samples) as u32;
    let mut h = [0; HEADER];
    h[..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..24].copy_from_slice(&[1, 0, 1, 0]);
    h[24..28].copy_from_slice(&(RATE as u32).to_le_bytes());
    h[28..32].copy_from_slice(&(2 * RATE as u32).to_le_bytes());
    h[32..36].copy_from_slice(&[2, 0, 16, 0]);
    h[36..40].copy_from_slice(b"data");
    h[40..].copy_from_slice(&bytes.to_le_bytes());
    h
}

pub fn encode(samples: &[f32]) -> Vec<u8> {
    let mut wav = Vec::with_capacity(HEADER + samples.len() * 2);
    wav.extend_from_slice(&header(samples.len()));
    for &value in samples {
        let pcm = (value.clamp(-1., 1.) * 32767.).round() as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}

pub fn decode(wav: &[u8]) -> Result<Vec<f32>> {
    ensure!(
        wav.len() > HEADER
            && wav.len() <= u32::MAX as usize
            && wav.len().is_multiple_of(2)
            && wav[..HEADER] == header((wav.len() - HEADER) / 2),
        "Expected a complete 24 kHz mono 16-bit PCM WAV with a 44-byte header"
    );
    Ok(wav[HEADER..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| i16::from_le_bytes(pair) as f32 / 32768.)
        .collect())
}

/// Low-pass before converting from 24 kHz to 16 kHz for recognition.
/// The sample centres alternate between integer and half-integer positions,
/// so only two sets of Hann-windowed sinc coefficients are needed.
pub fn for_recognition(samples: &[f32]) -> Vec<f32> {
    const HALF: usize = 24;
    const CUTOFF: f64 = 0.94 * 2. / 3.;
    let phases = [0., 0.5].map(|fraction| {
        std::array::from_fn::<_, { 2 * HALF + 1 }, _>(|i| {
            let d = i as f64 - HALF as f64 - fraction;
            let a = PI * CUTOFF * d;
            let sinc = if a == 0. { 1. } else { a.sin() / a };
            let window = if d.abs() <= HALF as f64 {
                0.5 + 0.5 * (PI * d / HALF as f64).cos()
            } else {
                0.
            };
            CUTOFF * sinc * window
        })
    });
    (0..samples.len() * 2 / 3)
        .map(|i| {
            let centre = i * 3 / 2;
            let from = centre.saturating_sub(HALF);
            let until = samples.len().min(centre + HALF + 1);
            let filter = &phases[i % 2][HALF.saturating_sub(centre)..];
            samples[from..until]
                .iter()
                .zip(filter)
                .map(|(&x, &tap)| x as f64 * tap)
                .sum::<f64>() as f32
        })
        .collect()
}

fn validate_times(len: usize, words: &[Word]) -> Result<()> {
    ensure!(!words.is_empty(), "Missing word times");
    let mut previous = 0.;
    let duration = len as f32 / RATE as f32;
    for word in words {
        ensure!(
            !word.w.trim().is_empty()
                && previous <= word.s
                && word.s < word.e
                && word.e <= duration,
            "Invalid timing for {:?} ({:.3}–{:.3} s)",
            word.w,
            word.s,
            word.e
        );
        previous = word.e;
    }
    Ok(())
}

#[derive(Debug)]
pub struct Report {
    seconds: f32,
    loudness: f64,
    peak_db: f32,
    words_per_minute: f32,
    pauses: usize,
    mean_pause: f32,
    close: usize,
    onsets: usize,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:.3} s, {:.1} LUFS, peak {:.1} dBFS, {:.1} words/min",
            self.seconds, self.loudness, self.peak_db, self.words_per_minute
        )?;
        if self.pauses > 0 {
            write!(f, ", {:.2} s mean pause", self.mean_pause)?;
        }
        write!(
            f,
            ", {}/{} measured word starts within 50 ms",
            self.close, self.onsets
        )
    }
}

pub fn check(samples: &[f32], words: &[Word]) -> Result<Report> {
    validate_times(samples.len(), words)?;
    let peak = samples.iter().copied().map(f32::abs).fold(0., f32::max);
    ensure!(
        samples.iter().all(|s| s.is_finite()) && peak <= 1.,
        "Invalid audio sample"
    );
    ensure!(
        !samples
            .windows(3)
            .any(|w| w.iter().all(|v| v.abs() >= 0.999)),
        "Clipping in recording"
    );
    let loudness = master::lufs(samples).context("Recording is silent or shorter than 400 ms")?;
    ensure!(
        (-24.0..=-12.0).contains(&loudness),
        "Unexpected loudness of {loudness:.1} LUFS"
    );
    let rms = levels(samples);
    let floor = rms.iter().copied().fold(0., f64::max) * 0.01;
    let tail = rms.iter().rev().take_while(|&&l| l < floor).count();
    ensure!(
        tail >= 6,
        "Speech ends without a pause and may be cut short"
    );

    let first = &words[0];
    let last = words.last().unwrap();
    // A short clip may have too few pauses to score onsets, or its
    // entire caption track may have shifted outside the search window.
    let lead = rms.iter().take_while(|&&l| l < floor).count();
    let frame_s = FRAME as f32 / RATE as f32;
    ensure!(
        (first.s - lead as f32 * frame_s).abs() <= 0.12
            && (last.e - (rms.len() - tail) as f32 * frame_s).abs() <= 0.12,
        "The first or last word falls outside the recorded speech"
    );
    for word in words {
        // Allow 40 ms for the model's internal boundaries between words.
        let from = ((word.s / frame_s) as usize).saturating_sub(8);
        let to = ((word.e / frame_s) as usize + 8).min(rms.len());
        ensure!(
            rms[from..to].iter().any(|&v| v >= floor),
            "No speech behind {:?} at {:.3} s",
            word.w,
            word.s
        );
    }
    let mut pauses = 0;
    let mut total = 0.;
    for pair in words.windows(2) {
        let gap = pair[1].s - pair[0].e;
        if gap >= 0.2 {
            pauses += 1;
            total += gap;
        }
        // A break that no comma or full stop asks for sounds as if the
        // voice had lost its place, half as long as this already.
        let quiet = phrases::quiet(&rms, &pair[0], &pair[1]).len() as f32 * frame_s;
        ensure!(
            quiet.max(gap) <= BREAK || !phrases::goes_on(&pair[0]),
            "The voice stops for {:.2} s between {:?} and {:?}. Word the sentence differently",
            quiet.max(gap),
            pair[0].w,
            pair[1].w
        );
    }
    // Compare the painted words against the waveform independently of
    // the duration model. Only onsets after a pause are unambiguous.
    let starts = timing::onsets(&levels(&master::clean(samples)), words, 0.25);
    let mut errors: Vec<_> = words
        .iter()
        .zip(starts)
        .filter_map(|(word, on)| on.map(|on| word.s - on.at))
        .collect();
    let onsets = errors.len();
    let close = errors.iter().filter(|d| d.abs() <= 0.0501).count();
    if onsets >= 3 {
        errors.sort_unstable_by(f32::total_cmp);
        let median = (errors[(onsets - 1) / 2] + errors[onsets / 2]) / 2.;
        ensure!(
            median.abs() <= 0.0301 && 4 * close >= 3 * onsets,
            "Caption timing drift ({close} of {onsets} measured starts within 50 ms, median offset {median:.3} s)"
        );
    }
    Ok(Report {
        seconds: samples.len() as f32 / RATE as f32,
        loudness,
        peak_db: 20. * peak.log10(),
        words_per_minute: 60. * words.len() as f32 / (last.e - first.s),
        pauses,
        mean_pause: total / pauses.max(1) as f32,
        close,
        onsets,
    })
}

#[cfg(test)]
mod tests;
