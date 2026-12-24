use super::*;
use std::io::Write;

fn word(text: &str, phonemes: &str) -> english::Word {
    english::Word {
        text: text.into(),
        phonemes: phonemes.into(),
    }
}

fn voice() -> Voice {
    Voice {
        vocab: serde_json::from_str(include_str!("../../data/vocab.json")).unwrap(),
        styles: (1..=LIMIT).map(|len| [len as f32; 256]).collect(),
    }
}

#[test]
fn padding_and_punctuation_contribute_time_but_do_not_light_up() {
    let sentence = [word("A,", "ə,"), word("“B.”", "“bi.”")];
    let input = voice().input(&sentence).unwrap();
    assert_eq!(input.ids, [0, 83, 3, 16, 14, 44, 51, 4, 15, 0]);
    assert_eq!(input.style[0], 8.);
    let words = input.timings(&[1; 10], RATE).unwrap();
    assert_eq!(words[0].w, "A,");
    assert_eq!((words[0].s, words[0].e), (0.07, 0.17));
    assert_eq!(words[1].w, "“B.”");
    assert_eq!((words[1].s, words[1].e), (0.47, 0.67));
}

#[test]
fn bad_readings_and_invalid_model_durations_fail_before_writing_captions() {
    let voice = voice();
    assert!(voice.input(&[]).is_err());
    assert!(voice.input(&[word("bad", "x☃")]).is_err());
    assert!(voice.input(&[word("…", "…")]).is_err());
    assert!(voice.input(&[word("big", &"a".repeat(LIMIT + 1))]).is_err());
    let full = voice.input(&[word("big", &"a".repeat(LIMIT))]).unwrap();
    assert_eq!(full.ids.len(), LIMIT + 2);
    let input = voice.input(&[word("a", "ə")]).unwrap();
    for durations in [&[1, 1][..], &[1, 0, 1], &[1, -1, 1], &[0, 0, 0]] {
        assert!(input.timings(durations, RATE).is_err());
    }
}

#[test]
fn the_teacher_mixes_two_voices_and_adjusts_only_the_delivery() {
    // The same NumPy layout as the model, with one known timbre and
    // zero delivery in each row. No model download needed.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("voices.bin");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, timbre) in [("af_heart.npy", 2_f32), ("af_bella.npy", -2_f32)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        let header = b"{'descr': '<f4', 'fortran_order': False, 'shape': (510, 1, 256), }";
        zip.write_all(b"\x93NUMPY\x01\0").unwrap();
        zip.write_all(&(header.len() as u16).to_le_bytes()).unwrap();
        zip.write_all(header).unwrap();
        let mut bytes = [0; 256 * 4];
        bytes[..4].copy_from_slice(&timbre.to_le_bytes());
        for _ in 0..510 {
            zip.write_all(&bytes).unwrap();
        }
    }
    drop(zip.finish().unwrap());
    let voice = Voice::load(&path).unwrap();
    assert_eq!(voice.styles[0][0], 1.);
    // Reference values for the four slider directions at two different
    // input lengths and opposite ends of the delivery vector.
    assert!((voice.styles[0][128] + 0.22484).abs() < 0.00001);
    assert!((voice.styles[507][255] - 0.19518).abs() < 0.00001);
}
