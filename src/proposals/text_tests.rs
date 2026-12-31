use super::*;

#[test]
fn a_name_is_one_short_line_of_text_that_shows() {
    assert_eq!(label("Deploy preview"), None);
    assert_eq!(
        label("  Deploy preview  "),
        None,
        "spaces at the ends are left off"
    );
    assert!(label("").unwrap().starts_with("The name is empty."));
    assert!(label("   ").unwrap().starts_with("The name is empty."));
    let long = "x".repeat(MAX_LABEL_CHARS + 1);
    assert!(label(&long).unwrap().contains("over 100 characters"));
    assert_eq!(
        label(&"é".repeat(MAX_LABEL_CHARS)),
        None,
        "counted in characters"
    );
    assert!(label("Deploy\npreview").unwrap().contains("line break"));
    assert!(
        label("Deploy\u{2028}preview")
            .unwrap()
            .contains("line break")
    );
    assert!(label("Deploy\tpreview").unwrap().contains("U+0009"));
}

/// A name or a note is one line that shows all it holds: anything that
/// shows nothing could make a name read like another, or a note say what
/// it doesn't.
#[test]
fn a_name_or_a_note_holds_nothing_that_shows_nothing() {
    let hidden = [
        '\u{202E}', '\u{2066}', '\u{200F}', '\u{061C}', '\u{200B}', '\u{200D}', '\u{FEFF}',
        '\u{3164}', '\u{2800}', '\u{FE0F}', '\u{E000}', '\u{378}', '\u{A0}', '\u{3000}',
    ];
    for c in hidden {
        let code = format!("U+{:04X}", u32::from(c));
        let why = label(&format!("Deploy{c}x")).unwrap_or_else(|| panic!("{code} went through"));
        assert!(why.contains(&code), "{why}");
        assert!(
            why.starts_with("The name has a character that doesn't show"),
            "{why}"
        );
        let why = reason(&format!("Fixes{c} it"), false).unwrap_or_else(|| panic!("{code}"));
        assert!(why.contains(&code), "{why}");
        let var = [("INPUT_X".to_string(), format!("line{c}"))];
        assert!(inputs(&var).is_some(), "{code} in a type's name");
    }
    // Emoji drawn with a joiner, too: a program can leave the joiner out.
    assert!(label("Greet \u{1F469}\u{200D}\u{1F467}").is_some());
}

/// What runs, and a description, may hold them: the sheet shows each as
/// its code (`fold`). Control characters stay out of both.
#[test]
fn what_runs_and_a_description_may_hold_them_and_show_them() {
    for c in ['\u{202E}', '\u{200D}', '\u{3164}', '\u{A0}', '\u{E0041}'] {
        let code = format!("U+{:04X}", u32::from(c));
        assert_eq!(line(&format!("echo ok{c}")), None, "{code}");
        assert_eq!(description(&format!("Says{c} hi")), None, "{code}");
    }
    assert!(line("echo \u{1b}[2J").unwrap().contains("U+001B"));
    assert!(description("Says \u{7} hi").unwrap().contains("U+0007"));
    assert!(description("Says\rhi").unwrap().contains("U+000D"));
}

#[test]
fn a_command_may_have_several_lines_and_tabs() {
    assert_eq!(line("cd app\n\tmake deps\nmake"), None);
    assert!(line("").unwrap().starts_with("The command is empty."));
    assert!(line("make\rclean").unwrap().contains("U+000D"));
    assert!(line("make\u{2029}clean").unwrap().contains("U+2029"));
    assert!(line("echo \u{7}").unwrap().contains("U+0007"));
    let long = "x".repeat(MAX_TEXT_BYTES + 1);
    assert!(line(&long).unwrap().contains("over 16 KiB"));
    assert_eq!(line(&"x".repeat(MAX_TEXT_BYTES)), None);
}

#[test]
fn a_command_is_kept_with_plain_line_ends() {
    assert_eq!(tidy_line("  make deps\r\nmake  \r\n"), "make deps\nmake");
}

#[test]
fn a_description_is_as_long_as_the_editor_takes() {
    assert_eq!(description(""), None);
    assert_eq!(description("Builds it.\nThen uploads it."), None);
    let most = crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS;
    assert_eq!(description(&"x".repeat(most)), None);
    assert!(
        description(&"x".repeat(most + 1))
            .unwrap()
            .contains("over 500")
    );
}

#[test]
fn a_reason_is_a_sentence_or_two_and_a_change_needs_one() {
    assert_eq!(reason("", false), None);
    let why = reason("  ", true).unwrap();
    assert!(why.contains("\"reason\"") && why.contains("why"), "{why}");
    assert_eq!(reason("Tokens expire after 15 minutes now.", true), None);
    assert!(reason("one\ntwo", false).unwrap().contains("line break"));
    let long = "x".repeat(MAX_REASON_CHARS + 1);
    assert!(reason(&long, true).unwrap().contains("over 300"));
}

#[test]
fn a_note_of_an_older_version_is_one_short_line() {
    assert_eq!(note(""), None);
    assert!(note("one\ntwo").unwrap().contains("line break"));
    let long = "x".repeat(MAX_NOTE_CHARS + 1);
    assert!(note(&long).unwrap().contains("over 120"));
}

#[test]
fn a_reply_travels_on_one_line_without_what_hides() {
    assert_eq!(
        tidy_reply("  Thanks!\nUse staging.  "),
        "Thanks! Use staging."
    );
    assert_eq!(tidy_reply("ok\u{202E}\u{7}\u{200D}\u{3164}\u{E000}"), "ok");
    assert_eq!(tidy_reply("a\u{A0}b\tc"), "a b c");
    let long = "y".repeat(MAX_REPLY_CHARS + 50);
    assert_eq!(tidy_reply(&long).chars().count(), MAX_REPLY_CHARS);
}

/// Marks stacked on a letter draw over the lines around it: a name, a
/// reason and an input's or a type's name hold at most two on one.
#[test]
fn a_name_or_a_reason_has_at_most_two_marks_on_a_character() {
    let zalgo = format!("Deploy{}", "\u{301}\u{346}".repeat(40));
    let why = label(&zalgo).unwrap();
    assert!(
        why.starts_with("The name has 80 marks stacked on one character."),
        "{why}"
    );
    let why = reason(&format!("Fixes{}", "\u{301}".repeat(3)), false).unwrap();
    assert!(why.starts_with("The reason has 3 marks"), "{why}");
    let var = [(
        "INPUT_X".to_string(),
        format!("line{}", "\u{301}".repeat(3)),
    )];
    assert!(inputs(&var).is_some());
    assert_eq!(label("Vi\u{1EC7}t"), None);
    assert_eq!(label("Vie\u{323}\u{302}t"), None);
    // What runs and a description may hold them: the sheet counts them.
    assert_eq!(line(&format!("echo {zalgo}")), None);
    assert_eq!(description(&zalgo), None);
}

#[test]
fn words_from_another_computer_keep_two_marks_on_a_character() {
    let piled = format!("Mac{} mini", "\u{301}".repeat(30));
    assert_eq!(tidy(&piled, 100), "Mac\u{301}\u{301} mini");
    assert_eq!(tidy_reply("Vie\u{323}\u{302}t"), "Vie\u{323}\u{302}t");
}

#[test]
fn a_name_is_kept_with_one_space_between_words() {
    assert_eq!(tidy_label("  Deploy   to  staging "), "Deploy to staging");
    assert_eq!(tidy_label("Lint"), "Lint");
}
