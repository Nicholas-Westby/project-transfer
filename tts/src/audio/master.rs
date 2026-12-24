//! Remove the model's rumble and bring each step to the same volume.
//! Keep the samples where they are so the captions need no extra delay.

use super::{FRAME, RATE, levels};
use std::collections::VecDeque;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

fn filter(x: &mut [f64], [b0, b1, b2, a1, a2]: [f64; 5]) {
    let (mut z1, mut z2) = (0., 0.);
    for sample in x {
        let y = b0 * *sample + z1;
        z1 = b1 * *sample - a1 * y + z2;
        z2 = b2 * *sample - a2 * y;
        *sample = y;
    }
}

fn high_pass(hz: f64, q: f64) -> [f64; 5] {
    let w = TAU * hz / RATE as f64;
    let alpha = w.sin() / (2. * q);
    let base = 1. + alpha;
    let b = (1. + w.cos()) / (2. * base);
    [b, -2. * b, b, -2. * w.cos() / base, (1. - alpha) / base]
}

/// Reflect the ends to avoid ringing. Running the fourth-order Butterworth
/// filter in both directions avoids shifting the start of a syllable.
pub(super) fn clean(audio: &[f32]) -> Vec<f32> {
    let pad = (RATE / 4).min(audio.len().saturating_sub(1));
    if pad == 0 {
        return audio.to_vec();
    }
    let last = audio.len() - 1;
    let mut x = Vec::with_capacity(audio.len() + 2 * pad);
    x.extend(
        (1..=pad)
            .rev()
            .map(|i| 2. * audio[0] as f64 - audio[i] as f64),
    );
    x.extend(audio.iter().map(|&s| s as f64));
    x.extend((1..=pad).map(|i| 2. * audio[last] as f64 - audio[last - i] as f64));
    for _ in 0..2 {
        for q in [0.5411961, 1.3065630] {
            filter(&mut x, high_pass(70., q));
        }
        x.reverse();
    }
    x[pad..pad + audio.len()]
        .iter()
        .map(|&s| s as f32)
        .collect()
}

// K-weighting boosts the upper frequencies by 4 dB above 1.5 kHz.
fn high_shelf() -> [f64; 5] {
    let a = 10_f64.powf(4. / 40.);
    let w = TAU * 1500. / RATE as f64;
    let c = w.cos();
    let k = a.sqrt() * w.sin() / FRAC_1_SQRT_2;
    let base = a + 1. - (a - 1.) * c + k;
    [
        a * (a + 1. + (a - 1.) * c + k) / base,
        -2. * a * (a - 1. + (a + 1.) * c) / base,
        a * (a + 1. + (a - 1.) * c - k) / base,
        2. * (a - 1. - (a + 1.) * c) / base,
        (a + 1. - (a - 1.) * c - k) / base,
    ]
}

/// Integrated loudness (BS.1770). Exclude silence in two passes, first
/// below -70 LUFS and then 10 dB below the mean of the surviving blocks.
pub(super) fn lufs(audio: &[f32]) -> Option<f64> {
    let mut x: Vec<_> = audio.iter().map(|&s| s as f64).collect();
    filter(&mut x, high_shelf());
    filter(&mut x, high_pass(38., 0.5));
    let level = |power: f64| -0.691 + 10. * power.log10();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let mut powers: Vec<_> = x
        .windows(RATE * 4 / 10)
        .step_by(RATE / 10)
        .map(|block| block.iter().map(|s| s * s).sum::<f64>() / block.len() as f64)
        .filter(|&p| level(p) >= -70.)
        .collect();
    if powers.is_empty() {
        return None;
    }
    let gate = mean(&powers) * 0.1;
    powers.retain(|&p| p > gate);
    Some(level(mean(&powers)))
}

/// Adapt the 2:1 compressor to the voice. Begin 8 dB below the 95th
/// percentile of the speech levels, with a 5 ms attack and 120 ms release.
fn compress(x: &mut [f32]) {
    let mut gains: Vec<_> = levels(x).iter().map(|v| 20. * (v + 1e-9).log10()).collect();
    if gains.len() < 10 {
        return;
    }
    let floor = gains.iter().copied().fold(f64::NEG_INFINITY, f64::max) - 40.;
    let mut speech: Vec<_> = gains.iter().copied().filter(|&l| l > floor).collect();
    speech.sort_unstable_by(f64::total_cmp);
    let last = speech.len() - 1;
    let at = 0.95 * last as f64;
    let i = at as usize;
    let threshold = speech[i] + (speech[last.min(i + 1)] - speech[i]) * at.fract() - 8.;
    let mut gain = 0.;
    let attack = (-1.0_f64).exp();
    let release = (-5.0_f64 / 120.).exp();
    for level in &mut gains {
        let want = -0.5 * (*level - threshold).max(0.);
        let coefficient = if want < gain { attack } else { release };
        gain = coefficient * gain + (1. - coefficient) * want;
        *level = gain;
    }
    // Interpolate between frame centres to avoid sudden changes in gain.
    let last = gains.len() - 1;
    for (i, sample) in x.iter_mut().enumerate() {
        let at = (i as f64 / FRAME as f64 - 0.5).clamp(0., last as f64);
        let j = at as usize;
        let db = gains[j] + (gains[last.min(j + 1)] - gains[j]) * at.fract();
        *sample *= 10_f64.powf(db / 20.) as f32;
    }
}

/// Hold the smallest safe gain for 3 ms on each side of a peak, then
/// smooth it over the same window. Even the smoothed gain caps that peak.
fn limit(x: &mut [f32]) -> bool {
    const HALF: usize = 3 * RATE / 1000;
    let ceiling = 10_f64.powf(-1. / 20.);
    if x.iter().all(|v| (v.abs() as f64) <= ceiling) {
        return false;
    }
    let mut queue = VecDeque::<(usize, f64)>::new();
    let mut held = Vec::with_capacity(x.len());
    for i in 0..x.len() + HALF {
        if let Some(s) = x.get(i) {
            let gain = (ceiling / s.abs() as f64).min(1.);
            while queue.back().is_some_and(|&(_, g)| g >= gain) {
                queue.pop_back();
            }
            queue.push_back((i, gain));
        }
        if i >= HALF {
            while queue[0].0 + 2 * HALF < i {
                queue.pop_front();
            }
            held.push(queue[0].1);
        }
    }
    // Repeat the edge values outside the sample range.
    let last = held.len() - 1;
    let mut sum = held[0] * HALF as f64;
    sum += (0..=HALF).map(|i| held[i.min(last)]).sum::<f64>();
    for (i, sample) in x.iter_mut().enumerate() {
        *sample *= (sum / (2 * HALF + 1) as f64) as f32;
        sum += held[(i + HALF + 1).min(last)] - held[i.saturating_sub(HALF)];
    }
    true
}

pub(super) fn master(audio: &[f32]) -> Vec<f32> {
    let mut x = clean(audio);
    compress(&mut x);
    // The limiter can pull the final loudness down a little.
    for _ in 0..2 {
        let Some(level) = lufs(&x) else {
            limit(&mut x);
            break;
        };
        let gain = 10_f64.powf((-16. - level) / 20.) as f32;
        for s in &mut x {
            *s *= gain;
        }
        if !limit(&mut x) {
            break;
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_at_the_edges_and_in_the_middle_stay_under_the_ceiling() {
        for n in [1, FRAME / 2, RATE] {
            let mut x = vec![0.1; n];
            for i in [0, n / 2, n - 1] {
                x[i] = -4.;
            }
            assert!(limit(&mut x));
            assert!(x.iter().all(|s| s.abs() < 0.892));
            assert!(x[0].abs() > 0.89);
        }
    }
}
