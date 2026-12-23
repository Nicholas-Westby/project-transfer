//! The chime that says another computer asks something of this one's user:
//! a proposal, a run to approve or a request to pair. It is a motif of its
//! own, so no one takes it for a message or a mail arriving. G, down a
//! fifth to C, then up a sixth to A: quick, quick, and the last let ring,
//! like soft mallets on a vibraphone's bars, in about 0.85 s. Not the
//! rising chord many notifications play, nor a doorbell's falling third.
//! It is made here, sample by sample, so it sounds the same on every
//! computer.
//!
//! Each note is the bar's tone with its octave and the octave above that,
//! which fade sooner: round, and every part of it in tune with the rest.
//! Each comes in over a soft fade and the whole ends with one, so no
//! edge clicks.

use std::f32::consts::PI;
use std::sync::OnceLock;

/// Samples a second: one any sound card plays as it is.
pub const RATE: u32 = 44_100;
/// How long it lasts, in seconds.
pub const SECONDS: f32 = 0.85;
/// How loud its loudest sample is, of the loudest there can be: soft
/// beside the sounds a system plays.
pub const PEAK: f32 = 0.5;

/// One mallet on one bar.
#[derive(Clone, Copy)]
struct Note {
    /// In Hz.
    freq: f32,
    /// When it is struck, in seconds from the start.
    start: f32,
    /// How long its tone takes to fall to about a third, in seconds.
    ring: f32,
    /// How hard it is struck, of the hardest.
    loud: f32,
}

/// G5, C5 and A5, tuned to C as a fifth and a sixth above it, which sound
/// smoother together than a piano's tuning: two quick ones, as if damped,
/// and the last let ring.
const NOTES: [Note; 3] = [
    Note {
        freq: 784.88,
        start: 0.0,
        ring: 0.10,
        loud: 0.8,
    },
    Note {
        freq: 523.25,
        start: 0.09,
        ring: 0.10,
        loud: 0.9,
    },
    Note {
        freq: 872.08,
        start: 0.27,
        ring: 0.30,
        loud: 1.0,
    },
];
/// (times the note's frequency, how loud, how soon it fades of the note's
/// ring): the tone, its octave and the octave above, as a vibraphone's
/// bars are tuned.
const PARTIALS: [(f32, f32, f32); 3] = [(1.0, 1.0, 1.0), (2.0, 0.15, 0.5), (4.0, 0.05, 0.25)];
/// How long a note takes to come in.
const ATTACK: f32 = 0.012;
/// How long the end takes to fade out.
const RELEASE: f32 = 0.2;

/// The chime, as numbers from -1 to 1.
pub fn samples() -> Vec<f32> {
    let len = (SECONDS * RATE as f32) as usize;
    let mut out = vec![0.0f32; len];
    for (n, s) in out.iter_mut().enumerate() {
        let t = n as f32 / RATE as f32;
        *s = NOTES.iter().map(|note| sound(note, t - note.start)).sum();
    }
    let loudest = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let release = (RELEASE * RATE as f32) as usize;
    for (n, s) in out.iter_mut().enumerate() {
        let left = len - 1 - n;
        *s *= PEAK / loudest * rise(left as f32 / release as f32);
    }
    out
}

/// One note `t` seconds after its mallet struck.
fn sound(note: &Note, t: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let attack = rise(t / ATTACK);
    let ring = PARTIALS.iter().map(|&(times, loud, fade)| {
        loud * (-t / (fade * note.ring)).exp() * (2.0 * PI * note.freq * times * t).sin()
    });
    note.loud * attack * ring.sum::<f32>()
}

/// From 0 to 1 along half a cosine as `x` goes from 0 to 1: it starts and
/// ends flat, which is what keeps a fade from clicking.
fn rise(x: f32) -> f32 {
    match x {
        x if x <= 0.0 => 0.0,
        x if x >= 1.0 => 1.0,
        x => 0.5 - 0.5 * (PI * x).cos(),
    }
}

/// The chime as a WAV file: 16-bit samples, one channel.
pub fn wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| to_wav(&samples()))
}

fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // one channel
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&pcm(*s).to_le_bytes());
    }
    out
}

/// A sample as a 16-bit one.
pub fn pcm(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

#[cfg(test)]
#[path = "chime_tests.rs"]
mod tests;
