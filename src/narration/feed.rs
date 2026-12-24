//! What is left to say, a few milliseconds at a time, so that a speaker
//! holds little of it when the voice is to stop. Each system's player only
//! passes on what it gets here: how to begin, how to stop without a click
//! and when there is no more is the same for all of them.

use super::recording::RATE;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// How many samples a player gets at a time: 20 ms.
pub(crate) const PIECE: usize = RATE / 50;
/// How long the voice takes to rise where it begins inside a sound: 5 ms.
const RISE: usize = RATE / 200;
/// How many pieces of silence follow a voice that was stopped, for a system
/// that drops the last of what it has as its device closes.
const HUSH: usize = 2;

pub(crate) struct Feed {
    pcm: Vec<i16>,
    at: usize,
    /// Pieces of silence still to give, once the voice was stopped.
    hush: Option<usize>,
    stop: Arc<AtomicBool>,
    started: Option<mpsc::Sender<Instant>>,
}

impl Feed {
    pub(super) fn new(
        mut pcm: Vec<i16>,
        stop: Arc<AtomicBool>,
        started: mpsc::Sender<Instant>,
    ) -> Self {
        let rise = RISE.min(pcm.len());
        fade(&mut pcm[..rise], |done| done);
        Self {
            pcm,
            at: 0,
            hush: None,
            stop,
            started: Some(started),
        }
    }

    /// The next piece, or None once there is no more. Asked to stop, it
    /// lets the sound under way fall silent in one last piece, and gives
    /// nothing at all where none has begun.
    pub(crate) fn next(&mut self) -> Option<&[i16]> {
        static SILENCE: [i16; PIECE] = [0; PIECE];
        if let Some(left) = &mut self.hush {
            *left = left.checked_sub(1)?;
            return Some(&SILENCE);
        }
        let from = self.at;
        self.at = (from + PIECE).min(self.pcm.len());
        let piece = &mut self.pcm[from..self.at];
        if self.stop.load(Ordering::Acquire) {
            self.hush = Some(if from == 0 { 0 } else { HUSH });
            fade(piece, |done| 1. - done);
        }
        (!piece.is_empty() && self.hush != Some(0)).then_some(&*piece)
    }

    /// The speaker has played `heard` samples by now. The captions wait for
    /// the first word of it, as a speaker can take a while to begin.
    pub(crate) fn playing(&mut self, heard: usize) {
        if let Some(started) = self.started.take() {
            let ago = Duration::from_secs_f64(heard as f64 / RATE as f64);
            let _ = started.send(Instant::now() - ago);
        }
    }
}

/// Turns the volume over the whole of `pcm`, along a curve without corners:
/// `level` gives the way from silence to full for each part of it.
fn fade(pcm: &mut [i16], level: impl Fn(f32) -> f32) {
    let len = pcm.len() as f32;
    for (i, x) in pcm.iter_mut().enumerate() {
        let level = level((i as f32 + 0.5) / len);
        let gain = 0.5 - 0.5 * (std::f32::consts::PI * level).cos();
        *x = (f32::from(*x) * gain) as i16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(pieces: usize) -> Vec<i16> {
        let turn = std::f32::consts::TAU * 200. / RATE as f32;
        (0..pieces * PIECE)
            .map(|i| ((i as f32 * turn).cos() * 20_000.) as i16)
            .collect()
    }

    fn feed(pcm: Vec<i16>) -> (Feed, Arc<AtomicBool>, mpsc::Receiver<Instant>) {
        let stop = Arc::new(AtomicBool::new(false));
        let (started, heard) = mpsc::channel();
        (Feed::new(pcm, stop.clone(), started), stop, heard)
    }

    /// The largest step from one sample to the next, silence before and
    /// after them included. A click is one no sound of theirs would make.
    fn step(pcm: &[i16]) -> i32 {
        let all = [&[0], pcm, &[0]].concat();
        let step = |w: &[i16]| (i32::from(w[1]) - i32::from(w[0])).abs();
        all.windows(2).map(step).max().unwrap()
    }

    #[test]
    fn a_voice_that_runs_to_its_end_is_given_whole_and_rises_from_silence() {
        let pcm = tone(3);
        let (mut feed, ..) = feed(pcm[..PIECE * 5 / 2].to_vec());
        let mut heard = Vec::new();
        while let Some(piece) = feed.next() {
            heard.extend_from_slice(piece);
        }
        assert_eq!(heard.len(), PIECE * 5 / 2);
        assert_eq!(heard[RISE..], pcm[RISE..PIECE * 5 / 2]);
        assert!(step(&pcm[..PIECE]) >= 20_000);
        assert!(step(&heard[..PIECE * 2]) <= 20_000);
        assert!(heard[0].abs() < 100 && feed.next().is_none());
    }

    #[test]
    fn a_voice_that_is_stopped_falls_silent_within_a_piece_and_does_not_click() {
        let (mut feed, stop, _heard) = feed(tone(50));
        let mut heard = Vec::new();
        for _ in 0..4 {
            heard.extend_from_slice(feed.next().unwrap());
        }
        stop.store(true, Ordering::Release);
        while let Some(piece) = feed.next() {
            heard.extend_from_slice(piece);
        }
        assert_eq!(heard.len(), (4 + 1 + HUSH) * PIECE);
        assert!(heard[5 * PIECE..].iter().all(|&x| x == 0));
        // A tone of 200 Hz goes 2.6% of its height from sample to sample.
        assert!(step(&heard) < 700, "{}", step(&heard));
        assert!(feed.next().is_none());
    }

    #[test]
    fn a_voice_that_is_stopped_before_it_began_is_not_heard_at_all() {
        let (mut feed, stop, heard) = feed(tone(3));
        stop.store(true, Ordering::Release);
        assert!(feed.next().is_none() && feed.next().is_none());
        drop(feed);
        assert!(heard.try_recv().is_err());
    }

    #[test]
    fn the_captions_hear_once_that_the_voice_began() {
        let (mut feed, _stop, heard) = feed(tone(1));
        feed.playing(0);
        feed.playing(0);
        assert!(heard.try_recv().is_ok() && heard.try_recv().is_err());
    }
}
