use super::super::custom::tests::{ticket, with};
use super::*;
use crate::input_types::{
    InputTypeId, MAX_EXAMPLE_CHARS, MAX_EXAMPLES, MAX_NAME_CHARS, MAX_PATTERN_CHARS,
};

#[test]
fn a_sound_type_has_nothing_to_fix() {
    assert_eq!(ticket().problems(&[]), Vec::<String>::new());
    // Its own entry in the list is not a second type of the same name.
    let t = ticket();
    assert_eq!(t.problems(std::slice::from_ref(&t)), Vec::<String>::new());
}

#[test]
fn names_what_to_fix_in_a_type() {
    let named = |name: &str| CustomType {
        name: name.into(),
        ..ticket()
    };
    assert_eq!(named("  ").problems(&[]), ["Give the type a name."]);
    assert_eq!(
        named(&"n".repeat(MAX_NAME_CHARS + 1)).problems(&[]),
        ["The name is longer than 60 characters. Shorten it."]
    );
    let other = CustomType {
        id: InputTypeId::new_v4(),
        ..ticket()
    };
    assert_eq!(
        named("ticket NUMBER").problems(&[other]),
        ["Another type is called “Ticket number”. Choose a different name."]
    );
    assert_eq!(
        named("whole number").problems(&[]),
        ["“Whole number” is one of the app's own types. Choose a different name."]
    );
    assert_eq!(
        with(" ").problems(&[])[0],
        "Write a pattern for values to fit."
    );
    assert_eq!(
        with("(").problems(&[])[0],
        "The pattern can't be read: unclosed group."
    );
    assert_eq!(
        with(&"a".repeat(MAX_PATTERN_CHARS + 1)).problems(&[])[0],
        "The pattern is longer than 1,000 characters. Shorten it."
    );
    assert_eq!(
        with(r"(\pL{1000}){1000}").problems(&[])[0],
        "The pattern asks for more than the app will work out. Make it simpler."
    );
}

#[test]
fn examples_must_be_what_their_list_says() {
    let mut t = ticket();
    t.valid = Vec::new();
    assert_eq!(
        t.problems(&[]),
        ["Add a value that fits, so whoever fills this in sees what to type."]
    );
    let mut t = ticket();
    t.valid.push("ab-1".into());
    t.invalid.push("XY-0000".into());
    assert_eq!(
        t.problems(&[]),
        [
            "“ab-1” is listed as fitting, but the pattern refuses it.",
            "“XY-0000” is listed as not fitting, but the pattern takes it."
        ]
    );
    let mut t = ticket();
    t.valid = (0..=MAX_EXAMPLES).map(|i| format!("AB-{i:04}")).collect();
    assert_eq!(
        t.problems(&[]),
        ["There are more than 10 values that fit. Remove some."]
    );
    let mut t = ticket();
    t.invalid = vec!["x".repeat(MAX_EXAMPLE_CHARS + 1)];
    assert_eq!(
        t.problems(&[]),
        ["A value that doesn't fit is longer than 200 characters. Shorten it."]
    );
}

#[test]
fn each_flaw_says_which_part_it_is_about_and_whether_that_part_is_only_empty() {
    let blank = CustomType {
        name: String::new(),
        pattern: String::new(),
        valid: Vec::new(),
        invalid: Vec::new(),
        ..ticket()
    };
    let parts: Vec<(Part, bool)> = blank
        .flaws(&[])
        .iter()
        .map(|f| (f.part, f.missing))
        .collect();
    assert_eq!(
        parts,
        [
            (Part::Name, true),
            (Part::Pattern, true),
            (Part::Fits, true)
        ]
    );
    let mut wrong = with("(");
    wrong.invalid = vec!["x".repeat(MAX_EXAMPLE_CHARS + 1)];
    let parts: Vec<(Part, bool)> = wrong
        .flaws(&[])
        .iter()
        .map(|f| (f.part, f.missing))
        .collect();
    assert_eq!(
        parts,
        [
            (Part::Pattern, false),
            (Part::Fits, true),
            (Part::Misfits, false)
        ]
    );
}

#[test]
fn a_pattern_that_sets_case_itself_is_told_to_use_the_tick() {
    // What the type says of itself comes from the tick, so the pattern
    // must not say otherwise.
    let say = "The pattern turns upper and lower case on or off itself, with `(?i)` or the \
               like. Take that out and use the tick below.";
    for p in ["(?i)ab", "a(?i:b)c", "(?-i)ab", "(?x)(?i) a b", "(?si)a.b"] {
        let t = CustomType {
            valid: vec!["ab".into()],
            ..with(p)
        };
        let flaws = t.flaws(&[]);
        assert!(
            flaws
                .iter()
                .any(|f| f.part == Part::Pattern && f.say == say),
            "{p}: {flaws:?}"
        );
    }
    // Other switches change nothing the type says of itself.
    let t = CustomType {
        valid: vec!["ab".into()],
        ..with("(?x) a b # two letters")
    };
    assert_eq!(t.problems(&[]), Vec::<String>::new());
    // Written out, the same letters are only text.
    let t = CustomType {
        valid: vec!["(?i)".into()],
        ..with(r"\(\?i\)")
    };
    assert_eq!(t.problems(&[]), Vec::<String>::new());
}
