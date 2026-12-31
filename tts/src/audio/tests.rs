use super::phrases::Part;
use super::*;

fn sentence() -> (Vec<f32>, Vec<Word>) {
    // The duration estimates include some of the 150 ms of quiet at
    // the end and miss a little of the leading sound.
    let mut samples = vec![0.; RATE * 7 / 10];
    for (i, v) in samples[RATE * 15 / 100..RATE * 55 / 100]
        .iter_mut()
        .enumerate()
    {
        *v = (2. * PI * 220. * i as f64 / RATE as f64).sin() as f32 * 0.03;
    }
    let words = vec![Word {
        w: "Done.".into(),
        s: 0.18,
        e: 0.65,
    }];
    (samples, words)
}

#[test]
fn trimming_and_joining_keep_word_times_and_the_requested_pause() {
    let (samples, words) = assemble(vec![sentence(); 3]).unwrap();
    assert_eq!(words.len(), 3);
    assert!((words[0].s - 0.115).abs() < 0.03);
    assert!((words[0].e - words[0].s - 0.4).abs() < 0.04);
    for i in 0..2 {
        let pause = words[i + 1].s - words[i].e;
        assert!((pause - 0.7).abs() < 0.08);
    }
    // From one step to the next it is as quiet as between two sentences.
    let after = samples.len() as f32 / RATE as f32 - words[2].e;
    assert!((after + words[0].s - 0.7).abs() < 0.08);
    let encoded = encode(&samples);
    let from_disk = decode(&encoded).unwrap();
    assert_eq!(samples.len(), from_disk.len());
    let report = check(&from_disk, &words).unwrap();
    assert_eq!(report.close, 3);
    assert!((report.loudness + 16.).abs() < 0.1);
}

/// `first` for 400 ms and another word after `pause` ms of quiet, which the
/// model has start 60 ms after its sound.
fn two_words(first: &str, pause: usize) -> Part {
    let mut samples = vec![0.; RATE * 3 / 2];
    for (from, to) in [(100, 500), (500 + pause, 1200)] {
        let part = &mut samples[from * RATE / 1000..to * RATE / 1000];
        for (i, v) in part.iter_mut().enumerate() {
            *v = (2. * PI * 220. * i as f64 / RATE as f64).sin() as f32 * 0.03;
        }
    }
    let word = |w: &str, s, e| Word { w: w.into(), s, e };
    let second = (500 + pause) as f32 / 1000.;
    let words = vec![word(first, 0.1, 0.5), word("then.", second + 0.06, 1.2)];
    assemble(vec![(samples, words)]).unwrap()
}

#[test]
fn a_pause_nobody_wrote_is_cut_short_and_one_at_a_comma_stays() {
    for (first, pause, stays) in [
        ("list", 270, 0.1),
        ("list", 120, 0.1),
        ("list", 80, 0.08),
        ("list,", 270, 0.27),
    ] {
        let (samples, words) = two_words(first, pause);
        // Known by its sound, a word starts there. After less quiet than
        // that takes, it starts where the model has it.
        let late = if pause > 200 { 0. } else { 0.06 };
        let apart = words[1].s - words[0].s - 0.4 - late;
        assert!((apart - stays).abs() < 0.03, "{first} {pause}: {apart}");
        let quiet = phrases::quiet(&levels(&samples), &words[0], &words[1]);
        let quiet = (quiet.len() * FRAME) as f32 / RATE as f32;
        assert!((quiet - stays).abs() < 0.03, "{first} {pause}: {quiet}");
        // And what is left of the first word is all of it.
        assert!((words[0].e - words[0].s - 0.4).abs() < 0.03);
    }
}

#[test]
fn a_first_word_that_the_model_has_late_starts_with_its_sound() {
    let (samples, mut words) = sentence();
    // The sound begins at 0.15 s.
    words[0].s = 0.3;
    let (samples, words) = assemble(vec![(samples, words)]).unwrap();
    assert!((words[0].s - 0.115).abs() < 0.03, "{}", words[0].s);
    check(&samples, &words).unwrap();
}

#[test]
fn a_recording_that_stops_inside_a_phrase_is_refused() {
    // As a voice that is changed by hand might leave it.
    let (samples, mut words) = two_words("list,", 270);
    check(&samples, &words).unwrap();
    words[0].w = "list".into();
    let why = check(&samples, &words).unwrap_err().to_string();
    assert!(why.contains("stops for 0.2"), "{why}");
    assert!(why.contains("between \"list\" and \"then.\""), "{why}");
}

#[test]
fn damaged_or_unrelated_recordings_are_rejected() {
    let (mut samples, mut words) = assemble(vec![sentence(); 3]).unwrap();
    let mut wav = encode(&samples);
    assert!(decode(&[]).is_err());
    assert!(decode(&wav[..wav.len() - 2]).is_err());
    wav[22] = 2;
    assert!(decode(&wav).is_err());
    for w in &mut words {
        w.s += 0.12;
    }
    assert!(check(&samples, &words).is_err());
    let (_, good_words) = assemble(vec![sentence(); 3]).unwrap();
    assert!(check(&samples, &good_words[1..]).is_err());
    samples[3000..3004].fill(1.);
    assert!(check(&samples, &good_words).is_err());
    samples.fill(0.);
    assert!(check(&samples, &good_words).is_err());
    assert!(assemble(vec![(samples, good_words)]).is_err());
}

#[test]
fn recognition_gets_sixteen_khz_with_the_speech_band_preserved() {
    let speech = vec![0.125; RATE];
    let down = for_recognition(&speech);
    assert_eq!(down.len(), 16_000);
    assert!(down[64..15936].iter().all(|x| (x - 0.125).abs() < 0.001));
    let alternating: Vec<_> = [0.125, -0.125].into_iter().cycle().take(RATE).collect();
    let down = for_recognition(&alternating);
    assert!(down[64..15936].iter().all(|x| x.abs() < 0.001));
}
