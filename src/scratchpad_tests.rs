use super::*;

fn note(name: &str, text: &str) -> Note {
    Note {
        name: name.into(),
        text: text.into(),
    }
}

fn why(name: &str, text: &str) -> String {
    note(name, text).checked().unwrap_err()
}

#[test]
fn a_note_is_kept_as_it_shows() {
    // Line ends as Windows writes them come down to the one the field
    // shows. A name keeps one plain space between its words, so none can
    // be padded out to wrap into a row of its own.
    let kept = note("  Seed \u{a0}  list \t", "one\r\ntwo\r\n\tthree  \u{a0}x").checked();
    assert_eq!(
        kept.unwrap(),
        note("Seed list", "one\ntwo\n\tthree  \u{a0}x")
    );
    // What writing needs stays: an emoji with its selector, a family
    // joined into one picture, a keycap, a Persian word with its
    // non-joiner, an accent that Unicode keeps apart.
    for name in ["⚠️ Plan", "❤️", "👨‍👩‍👧", "1️⃣", "می‌خواهم", "ệ e\u{323}\u{302}"]
    {
        let same = note(name, name).checked().unwrap();
        assert_eq!(same, note(name, name), "{name}");
    }
    assert!(!note("⚠️", "👨‍👩‍👧\n\tمی‌خواهم").hides());
}

#[test]
fn what_would_not_show_is_named_with_its_place() {
    // Each of these draws as nothing in the field, so Copy text would
    // carry more than the note showed.
    for (hidden, code) in [
        ('\u{200b}', "U+200B"),
        ('\u{202e}', "U+202E"),
        ('\u{ad}', "U+00AD"),
        ('\u{feff}', "U+FEFF"),
        ('\u{2028}', "U+2028"),
        ('\u{e0041}', "U+E0041"),
        ('\r', "U+000D"),
        ('\0', "U+0000"),
        ('\u{1b}', "U+001B"),
    ] {
        let text = format!("one\ntwo\npay{hidden}load");
        let said = why("Seeds", &text);
        assert!(
            said.starts_with("Line 3 of the note has a character"),
            "{said}"
        );
        assert!(said.contains(code), "{said}");
        assert!(note("Seeds", &text).hides(), "{code}");
        let said = why(&format!("Se{hidden}eds"), "text");
        match hidden {
            '\r' | '\u{2028}' => assert_eq!(said, "Keep the note name to one line."),
            _ => assert!(
                said.contains("The note name") && said.contains(code),
                "{said}"
            ),
        }
    }
    assert_eq!(why("Se\neds", "text"), "Keep the note name to one line.");
    assert!(
        why("Seeds", "a\tb\nz\u{300}\u{301}\u{302}").starts_with("Line 2 of the note has 3 marks")
    );
    assert!(why("S\u{300}\u{301}\u{302}", "text").starts_with("The note name has 3 marks"));
}

#[test]
fn a_note_needs_a_name_that_shows_and_some_text_within_the_limits() {
    for name in ["", "  ", "\u{200d}", "\u{fe0f} "] {
        assert_eq!(why(name, "text"), "Give the note a name.", "{name:?}");
    }
    assert!(note(&"é".repeat(80), "text").checked().is_ok());
    assert_eq!(
        why(&"é".repeat(81), "text"),
        "Keep the note name to 80 characters or fewer."
    );
    assert_eq!(why("Seeds", ""), "Enter the note's text.");
    assert!(note("Seeds", &"x".repeat(MAX_BYTES)).checked().is_ok());
    assert_eq!(
        why("Seeds", &"x".repeat(MAX_BYTES + 1)),
        "Shorten the note's text to 64 KiB or less."
    );
    // Counted as it is kept: these lines end in CR LF until then.
    assert!(
        note("Seeds", &"x\r\n".repeat(MAX_BYTES / 2))
            .checked()
            .is_ok()
    );
    // Far too much is turned away before it is read through.
    assert!(why("Seeds", &"\u{200b}".repeat(MAX_BYTES)).starts_with("Use at most 80"));
    assert!(why(&"n".repeat(321), "text").starts_with("Use at most 80"));
}

#[test]
fn removing_what_is_hidden_leaves_a_note_that_passes() {
    let dirty = note(
        "\u{feff}Se\u{200b}eds ❤️",
        "one\r\ntwo\r\u{202e}\u{ad}\n\tthree 👨‍👩‍👧\0",
    );
    assert!(dirty.hides());
    let clean = dirty.without_hidden();
    assert_eq!(clean, note("Seeds ❤️", "one\ntwo\n\tthree 👨‍👩‍👧"));
    assert!(!clean.hides());
    assert_eq!(clean.clone().checked().unwrap(), clean);
}
