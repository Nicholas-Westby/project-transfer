//! Nobody hears these tests: they read the chime's samples, for how long
//! and loud it is, how it fades, that nothing in it clicks, and what its
//! notes are.

use super::*;

fn ms(n: f32) -> usize {
    (n / 1000.0 * RATE as f32) as usize
}

fn loudest(s: &[f32]) -> f32 {
    s.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn it_lasts_under_a_second() {
    let all = samples();
    let seconds = all.len() as f32 / RATE as f32;
    assert!((0.75..=0.95).contains(&seconds), "{seconds} s");
}

#[test]
fn it_is_soft() {
    let all = samples();
    let peak = loudest(&all);
    assert!((PEAK - 0.001..=PEAK + 0.001).contains(&peak), "{peak}");
    // Loud enough to be heard over a quiet room, four fifths of the way in.
    let tail = &all[all.len() * 4 / 5..all.len() * 4 / 5 + ms(10.0)];
    assert!(loudest(tail) > 0.02, "it dies too soon");
}

#[test]
fn it_fades_in_and_out_to_silence() {
    let all = samples();
    assert_eq!((all[0], all[all.len() - 1]), (0.0, 0.0));
    let first = loudest(&all[..ms(1.0)]);
    assert!(first < 0.05, "starts at {first}");
    let last = loudest(&all[all.len() - ms(10.0)..]);
    assert!(last < 0.002, "ends at {last}");
}

/// Each note comes in softly, over ATTACK, rather than with a strike.
#[test]
fn each_note_comes_in_softly() {
    let all = samples();
    for n in NOTES {
        let at = (n.start * RATE as f32) as usize;
        let before = loudest(&all[at.saturating_sub(ms(2.0))..at]);
        let soon = loudest(&all[at..at + ms(2.0)]);
        let later = loudest(&all[at + ms(12.0)..at + ms(20.0)]);
        assert!(
            soon - before < 0.1,
            "{} Hz steps in: {before} to {soon}",
            n.freq
        );
        assert!(later > soon, "{} Hz grows over its attack", n.freq);
    }
}

/// A click is a step: it shows as a jump in how fast the wave turns,
/// which a tone this soft never makes.
#[test]
fn nothing_in_it_clicks() {
    let all = samples();
    let turns = all.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
    let sharpest = turns.fold(0.0f32, f32::max);
    // The most a pure tone at the highest partial turns in a sample, at
    // the chime's peak.
    let top = NOTES.iter().map(|n| n.freq).fold(0.0, f32::max) * PARTIALS[2].0;
    let step = 2.0 * (PI * top / RATE as f32).sin();
    assert!(sharpest < PEAK * step * step, "{sharpest}");
    assert!(sharpest < 0.05, "{sharpest}");
}

/// Not the rising chord many notifications play, nor a doorbell's falling
/// third: down a fifth, then up a sixth, past where it began.
#[test]
fn its_notes_dip_and_then_lift() {
    let f: Vec<f32> = NOTES.iter().map(|n| n.freq).collect();
    assert!(f[1] < f[0] && f[0] < f[2], "{f:?}");
    let near = |ratio: f32, want: f32| (ratio / want - 1.0).abs() < 0.003;
    assert!(near(f[0] / f[1], 3.0 / 2.0), "a fifth down");
    assert!(near(f[2] / f[1], 5.0 / 3.0), "a sixth up");
    // Consonant: no two of its notes a semitone, a tritone or a seventh
    // apart, in any octave.
    for (i, a) in f.iter().enumerate() {
        for b in &f[i + 1..] {
            let mut r = a.max(*b) / a.min(*b);
            while r >= 2.0 {
                r /= 2.0;
            }
            let semis = 12.0 * r.log2();
            for harsh in [1.0, 6.0, 10.0, 11.0] {
                assert!((semis - harsh).abs() > 0.5, "{a} and {b}: {semis}");
            }
        }
    }
}

/// Quick, quick, then the last let ring: a rhythm of its own.
#[test]
fn two_quick_notes_and_a_long_one() {
    let starts: Vec<f32> = NOTES.iter().map(|n| n.start).collect();
    let (first, second) = (starts[1] - starts[0], starts[2] - starts[1]);
    assert!((second / first - 2.0).abs() < 0.05, "{first} then {second}");
    assert!(NOTES[2].ring > 2.0 * NOTES[0].ring.max(NOTES[1].ring));
    // The last starts early enough to ring before the fade.
    assert!(starts[2] < SECONDS - RELEASE - 0.2);
}

#[test]
fn the_wav_is_one_any_player_reads() {
    let wav = wav();
    let all = samples();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(
        u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,
        wav.len() - 8
    );
    assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1, "one channel");
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), RATE);
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(wav.len(), 44 + all.len() * 2);
    let at = all.len() / 3;
    let kept = i16::from_le_bytes([wav[44 + at * 2], wav[45 + at * 2]]);
    assert_eq!(kept, pcm(all[at]));
    assert!(std::ptr::eq(wav, super::wav()), "made once");
}

#[test]
fn samples_out_of_range_are_held_at_the_ends() {
    assert_eq!(pcm(2.0), i16::MAX);
    assert_eq!(pcm(-2.0), -i16::MAX);
    assert_eq!(pcm(0.0), 0);
}

/// Also leaves the chime in `target/proposal-chime.wav`, for a person to
/// listen to. It plays nothing.
#[test]
#[ignore = "prints the chime's numbers for a person to look at"]
fn print_the_numbers() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("proposal-chime.wav"), wav()).unwrap();
    let all = samples();
    for at in (0..all.len()).step_by(ms(50.0)) {
        let window = &all[at..(at + ms(50.0)).min(all.len())];
        eprintln!("{:>4} ms {:.3}", at * 1000 / RATE as usize, loudest(window));
    }
    let turns = all.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
    eprintln!("sharpest turn {:.4}", turns.fold(0.0f32, f32::max));
    let steps = all.windows(2).map(|w| (w[1] - w[0]).abs());
    eprintln!("biggest step {:.4}", steps.fold(0.0f32, f32::max));
}
