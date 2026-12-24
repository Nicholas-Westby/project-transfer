//! Change the pace without changing the pitch. Overlap successive speech
//! frames at the closest matching waveform (WSOLA). Only one short clip
//! is stretched at a time, outside the UI thread.

use super::recording::RATE;

const HOP: usize = RATE / 50;
const BLEND: usize = HOP / 2;
const SEARCH: usize = RATE / 160;

pub(super) fn adjust(pcm: Vec<i16>, speed: f32) -> Vec<i16> {
    if speed == 1. {
        return pcm;
    }
    let input: Vec<f32> = pcm.into_iter().map(f32::from).collect();
    let len = (input.len() as f32 / speed).round() as usize;
    let mut out = vec![0.; len + BLEND];
    for i in (0..len).step_by(HOP) {
        // Always seek from the original timeline so the words stay in sync.
        let at = (i as f32 * speed).round() as usize;
        let mut start = at;
        if i != 0 && at + SEARCH + HOP + BLEND <= input.len() {
            let mut best = f32::INFINITY;
            for p in (at - SEARCH..=at + SEARCH).step_by(4) {
                let mut score = 0.;
                // Speech energy lies mainly below 3 kHz.
                for k in (0..BLEND).step_by(8) {
                    let d = out[i + k] - input[p + k];
                    score += d * d;
                }
                if score < best {
                    best = score;
                    start = p;
                }
            }
        }
        for (k, (&x, y)) in input[start.min(input.len())..]
            .iter()
            .zip(&mut out[i..])
            .take(HOP + BLEND)
            .enumerate()
        {
            let w = if i == 0 {
                1.
            } else {
                (k as f32 / BLEND as f32).min(1.)
            };
            *y += (x - *y) * w;
        }
    }
    out[..len].iter().map(|&y| y as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_length_changes_but_the_wave_period_stays_the_same() {
        let samples: Vec<_> = (0..RATE)
            .map(|n| ((std::f32::consts::TAU * n as f32 / 240.).sin() * 1000.) as i16)
            .collect();
        for speed in [0.8, 1., 1.25, 1.5] {
            let output = adjust(samples.clone(), speed);
            let expected = RATE as f32 / speed;
            assert_eq!(output.len(), expected.round() as usize);
            let rises = |w: &&[i16]| w[0] < 0 && w[1] >= 0;
            let crossings = output.windows(2).filter(rises).count();
            assert!((crossings as f32 - expected / 240.).abs() < 4.);
        }
    }
}
