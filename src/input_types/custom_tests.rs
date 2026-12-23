use super::*;
use crate::input_types::MAX_PATTERN_CHARS;

/// A ticket number such as AB-1234, as its user might set it up.
pub(in crate::input_types) fn ticket() -> CustomType {
    CustomType {
        id: InputTypeId::new_v4(),
        name: "Ticket number".into(),
        pattern: r"[A-Z]{2}-\d{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: vec!["ab-1234".into(), "AB-12".into()],
    }
}

pub(in crate::input_types) fn with(pattern: &str) -> CustomType {
    CustomType {
        pattern: pattern.into(),
        valid: Vec::new(),
        invalid: Vec::new(),
        ..ticket()
    }
}

#[test]
fn the_whole_value_must_fit() {
    let t = ticket();
    assert_eq!(t.check("AB-1234"), Ok(()));
    for v in ["AB-12345", "xAB-1234", "AB-1234 ", " AB-1234", "AB-1234x"] {
        assert_eq!(t.check(v), Err(String::new()), "{v}");
    }
    // An alternative is not cut short by one that fits the start.
    let t = with("a|ab");
    assert_eq!(t.check("ab"), Ok(()));
    assert!(t.check("abc").is_err());
    // Anchors a person writes anyway change nothing.
    let t = with(r"^\d+$");
    assert_eq!(t.check("42"), Ok(()));
    assert!(t.check("42\n").is_err());
}

#[test]
fn case_counts_unless_it_is_told_not_to() {
    let mut t = ticket();
    assert!(t.check("ab-1234").is_err());
    t.ignore_case = true;
    assert_eq!(t.check("ab-1234"), Ok(()));
    assert_eq!(t.check("Ab-1234"), Ok(()));
}

#[test]
fn nothing_fits_only_when_allowed_whatever_the_pattern_says() {
    let mut t = with(r"\d*");
    assert_eq!(t.check("").unwrap_err(), "It is empty.");
    t.allow_empty = true;
    assert_eq!(t.check(""), Ok(()));
    // Allowed, even though the pattern itself wants four digits.
    let mut t = ticket();
    t.allow_empty = true;
    assert_eq!(t.check(""), Ok(()));
}

#[test]
fn one_line_unless_several_are_allowed_and_then_each_must_fit() {
    let mut t = ticket();
    assert_eq!(
        t.check("AB-1234\nCD-5678").unwrap_err(),
        "It has more than one line."
    );
    assert_eq!(
        t.check("AB-1234\r").unwrap_err(),
        "It has more than one line."
    );
    t.several_lines = true;
    assert_eq!(t.check("AB-1234\nCD-5678"), Ok(()));
    assert_eq!(t.check("AB-1234\r\nCD-5678\n"), Ok(()));
    assert_eq!(
        t.check("AB-1234\nnope\nCD-5678").unwrap_err(),
        "Line 2 does not fit."
    );
    assert_eq!(
        t.check("AB-1234\n\nCD-5678").unwrap_err(),
        "Line 2 does not fit."
    );
    // One line that doesn't fit needs no line number.
    assert_eq!(t.check("nope"), Err(String::new()));
}

#[test]
fn whatever_ends_a_line_somewhere_makes_a_second_line() {
    // A pattern's dot takes these, and a program that reads line by line
    // may split on any of them.
    let t = with(".+");
    for v in [
        "a\u{0B}b",
        "a\u{0C}b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        assert_eq!(
            t.check(v).unwrap_err(),
            "It has more than one line.",
            "{v:?}"
        );
    }
    assert_eq!(t.check("a\tb"), Ok(()));
}

#[test]
fn the_short_classes_keep_their_meaning_in_a_pattern_with_room_to_read() {
    // With (?x) a pattern's own spaces count for nothing, in brackets too.
    assert_eq!(with(r"(?x) a \s b").check("a b"), Ok(()));
    assert!(with(r"(?x) a \s b").check("ab").is_err());
    assert!(with(r"(?x) a \S b").check("a b").is_err());
    assert_eq!(with(r"(?x) [\s,]+").check(" , "), Ok(()));
    assert!(with(r"(?x) \S+").check("a b").is_err());
}

#[test]
fn the_short_classes_mean_plain_digits_letters_and_spaces() {
    assert!(with(r"\d+").check("١٢٣").is_err());
    assert_eq!(with(r"\d+").check("123"), Ok(()));
    assert!(with(r"\w+").check("café").is_err());
    assert_eq!(with(r"\w+").check("cafe_1"), Ok(()));
    assert!(with(r"a\sb").check("a\u{a0}b").is_err());
    assert_eq!(with(r"a\sb").check("a b"), Ok(()));
    // Their opposites, and inside brackets.
    assert_eq!(with(r"\D+").check("é-x"), Ok(()));
    assert!(with(r"\D+").check("a1").is_err());
    assert_eq!(with(r"[\d.]+").check("1.5"), Ok(()));
    assert_eq!(with(r"[^\s]+").check("a\u{a0}b"), Ok(()));
    assert!(with(r"\S+").check("a b").is_err());
    // A backslash that is written out is not the start of a class.
    assert_eq!(with(r"\\d").check("\\d"), Ok(()));
    assert!(with(r"\\d").check("5").is_err());
    // Anything else keeps its usual meaning, letters with accents included.
    assert_eq!(with(r".+").check("café ١"), Ok(()));
    assert_eq!(with(r"\p{L}+").check("café"), Ok(()));
}

#[test]
fn a_pattern_that_cannot_be_read_fits_nothing() {
    for p in ["(", "a)|(b", "[a-", r"\q", "a{2,1}", "(?P<n>a)(?P<n>b)"] {
        let t = with(p);
        assert!(t.check("a").is_err(), "{p}");
        assert!(t.check("b").is_err(), "{p}");
    }
    let too_long = "a".repeat(MAX_PATTERN_CHARS + 1);
    assert!(with(&too_long).check(&too_long).is_err());
    assert!(with(r"(\pL{1000}){1000}").check("a").is_err());
}

#[test]
fn says_what_it_takes_in_words() {
    let t = ticket();
    assert_eq!(
        t.accepts(),
        r"Text that fits the pattern [A-Z]{2}-\d{4}, upper and lower case told apart. One line, not empty."
    );
    let t = CustomType {
        ignore_case: true,
        several_lines: true,
        allow_empty: true,
        ..ticket()
    };
    assert_eq!(
        t.accepts(),
        r"Text that fits the pattern [A-Z]{2}-\d{4}, upper and lower case alike. Several lines are fine when each fits, and so is nothing at all."
    );
}

#[test]
fn tidying_trims_and_drops_blank_examples() {
    let t = CustomType {
        name: "  Ticket number ".into(),
        pattern: " [A-Z]+ ".into(),
        valid: vec![" AB ".into(), "".into(), "AB".into()],
        invalid: vec!["  ".into(), "ab".into()],
        ..ticket()
    }
    .tidied();
    assert_eq!(t.name, "Ticket number");
    assert_eq!(t.pattern, "[A-Z]+");
    assert_eq!(t.valid, ["AB"]);
    assert_eq!(t.invalid, ["ab"]);
}

#[test]
fn tidying_keeps_a_space_the_pattern_wrote_out_at_its_end() {
    // Without it the pattern would end in a lone backslash and not read.
    let tidy = |p: &str| with(p).tidied().pattern;
    assert_eq!(tidy(r"a\  "), r"a\ ");
    assert_eq!(tidy(r"a\\  "), r"a\\");
    assert_eq!(tidy(r"a\\\ "), r"a\\\ ");
    assert_eq!(tidy("  a b  "), "a b");
}

#[test]
fn tidying_keeps_whatever_the_pattern_wrote_out_at_its_end_as_it_is() {
    // A tab or a line break after a backslash is that character, and a
    // space in its place would be another pattern.
    let tidy = |p: &str| with(p).tidied().pattern;
    assert_eq!(tidy("a\\\t  "), "a\\\t");
    assert_eq!(tidy("a\\\n\n"), "a\\\n");
    assert_eq!(tidy("a\\\\\t"), "a\\\\");
}

#[test]
fn a_part_this_version_does_not_know_is_not_read_past() {
    // Read without it, a rule a newer version added would let through
    // what it refuses.
    let id = InputTypeId::new_v4();
    let json = format!(r#"{{"id":"{id}","name":"Env","pattern":"a+","longest":3}}"#);
    assert!(serde_json::from_str::<CustomType>(&json).is_err());
}

#[test]
fn an_older_file_without_the_choices_reads_as_the_usual_ones() {
    let id = InputTypeId::new_v4();
    let json = format!(r#"{{"id":"{id}","name":"Env","pattern":"staging|production"}}"#);
    let t: CustomType = serde_json::from_str(&json).unwrap();
    assert!(!t.ignore_case && !t.several_lines && !t.allow_empty);
    assert!(t.valid.is_empty() && t.invalid.is_empty());
}

/// Its pattern has the say over blanks only where it takes nothing at all.
#[test]
fn a_type_that_takes_no_empty_value_takes_no_blank_one() {
    let mut t = with("[a-z ]*");
    for blank in [" ", "\t", "\u{A0}", "\u{200B}"] {
        let why = "It has nothing to read in it.".to_string();
        assert_eq!(t.check(blank), Err(why), "{blank:?}");
    }
    assert_eq!(t.check(" a "), Ok(()));
    t.allow_empty = true;
    assert_eq!((t.check(""), t.check("  ")), (Ok(()), Ok(())));
    assert_eq!(t.check("\t"), Err(String::new()));
}
