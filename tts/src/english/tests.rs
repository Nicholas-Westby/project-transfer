use super::*;

fn english() -> English {
    English {
        dictionary: serde_json::from_str(
            r#"{
          "A": "ˈA", "P": "pˈi", "I": "ˈI", "user": "jˈuzəɹ", "hour": "ˈWəɹ",
          "you": "ju", "ignore": "ɪɡnˈɔɹ", "file": "fˈIl", "delete": "dəlˈit",
          "replace": "ɹəplˈAs", "push": "pˈʊʃ", "dot": "dˈɑt", "plus": "plˈʌs",
          "record": {"DEFAULT": "ɹˈɛkəɹd", "VERB": "ɹəkˈɔɹd"},
          "point": "pˈYnt", "thousand": "θˈWzᵊnd",
          "two": "tˈu", "five": "fˈIv", "twenty": "twˈɛnti", "percent": "pəɹsˈɛnt"
        }"#,
        )
        .unwrap(),
        terms: serde_json::from_str(include_str!("../../data/terms.json")).unwrap(),
    }
}

fn say(e: &English, text: &str) -> Vec<String> {
    let speech = e.read(text).unwrap();
    let words: Vec<_> = speech.iter().flatten().map(|w| w.text.as_str()).collect();
    assert_eq!(words.join(" "), text);
    speech
        .iter()
        .map(|line| {
            line.iter()
                .map(|w| w.phonemes.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn weak_words_follow_the_next_sound_and_capitalization_gets_light_stress() {
    let e = english();
    assert_eq!(
        say(&e, "The user. The hour. You, the API. To ignore a file."),
        [
            "ðə jˈuzəɹ.",
            "ði ˈWəɹ.",
            "jˌu, ði ˌApˌiˈI.",
            "tʊ ɪɡnˈɔɹ ɐ fˈIl."
        ]
    );
}

#[test]
fn inflections_and_parts_of_speech_keep_their_readings() {
    assert_eq!(
        say(
            &english(),
            "To record the record. Files deleted, replaced, pushing."
        ),
        [
            "tə ɹəkˈɔɹd ðə ɹˈɛkəɹd.",
            "fˈIlz dəlˈiTᵻd, ɹəplˈAst, pˈʊʃɪŋ."
        ]
    );
}

#[test]
fn terms_file_names_numbers_and_key_combinations_keep_their_caption() {
    assert_eq!(
        say(&english(), "file.json 25% Ctrl+P."),
        ["fˈIl dˈɑt ʤˈAsˌɑn twˈɛnti fˈIv pəɹsˈɛnt kəntɹˈOl plˈʌs pˈi."]
    );
}

#[test]
fn explicit_readings_fix_unknown_words_and_can_override_the_dictionary() {
    let mut e = english();
    let error = e.read("Sundial.").unwrap_err().to_string();
    assert!(error.contains("Sundial"));
    assert!(e.pronounce("bad", " ").is_err());
    assert!(e.pronounce("bad", "☃").is_err());
    assert!(e.pronounce("bad", "ˈ").is_err());
    assert!(e.pronounce("two words", "fˈIl").is_err());
    e.pronounce("Sundial", "sˈʌndˌIəl").unwrap();
    e.pronounce("record", "ɹəkˈɔɹd").unwrap();
    assert_eq!(
        say(&e, "Sundial. The record."),
        ["sˈʌndˌIəl.", "ðə ɹəkˈɔɹd."]
    );
}

#[test]
fn spoken_numbers_keep_fractional_digits_and_identifiers_keep_their_word() {
    assert_eq!(
        say(&english(), "2,000 25.25% deleteFile."),
        ["tˈu θˈWzᵊnd twˈɛnti fˈIv pˈYnt tˈu fˈIv pəɹsˈɛnt dəlˈit fˈIl."]
    );
    assert!(english().read("2,00").is_err());
}
