use crate::chain::text_hash;
use crate::input_types::*;
use serde::Deserialize;
use serde_json::{Value, json};

fn text() -> InputType {
    InputType::builtin(TEXT).required()
}

/// Letters and spaces, or nothing at all when `allow_empty`.
fn size(allow_empty: bool) -> CustomType {
    CustomType {
        id: InputTypeId::from_u128(9),
        name: "Size".into(),
        pattern: "[a-z ]*".into(),
        ignore_case: false,
        several_lines: true,
        allow_empty,
        valid: vec!["small".into()],
        invalid: vec!["12".into()],
    }
}

fn why(kind: &InputType, value: &str) -> String {
    kind.check(value, None).unwrap_err()
}

/// Nothing anyone could read, though not all of it is empty.
const BLANKS: [&str; 6] = [
    " ",
    "\t",
    " \r\n\n ",
    "\u{A0}\u{3000}",
    "\u{2028}",
    "\u{200B}\u{FEFF}",
];

#[test]
fn an_input_that_must_have_an_answer_takes_no_blank_for_one() {
    assert_eq!(why(&text(), ""), "must not be left empty.");
    for blank in BLANKS {
        assert_eq!(
            why(&text(), blank),
            "must not be left empty. It has nothing to read in it.",
            "{blank:?}"
        );
        assert!(text().check_asking(blank).is_err(), "{blank:?}");
        assert_eq!(InputType::builtin(TEXT).check(blank, None), Ok(()));
    }
    // The last two are drawn where a font has them: one for private use,
    // as an Apple logo is, and one assigned to nothing yet.
    for answer in [
        "x",
        " x ",
        "one\n\ntwo\n",
        "0",
        "é",
        "\u{F8FF}",
        "\u{1FAFF}",
    ] {
        assert_eq!(text().check(answer, None), Ok(()), "{answer:?}");
    }
}

#[test]
fn a_type_that_never_takes_an_empty_value_stays_as_it_is() {
    for b in BUILTINS {
        let kind = InputType::builtin(b.id);
        let needs = kind.needs_answer().unwrap();
        assert_eq!(
            kind.clone().required() == kind,
            needs,
            "{} needs nothing more to be required",
            b.id
        );
        assert_eq!(kind.required().needs_answer(), Some(true), "{}", b.id);
        // What it says is what it does.
        let kind = InputType::builtin(b.id);
        if kind.files().is_none() {
            assert_eq!(kind.check("", None).is_err(), needs, "{}", b.id);
        }
    }
    assert_eq!(InputType::builtin(TEXT).needs_answer(), Some(false));
    assert_eq!(InputType::builtin("files").needs_answer(), Some(false));
    assert_eq!(InputType::builtin("file").needs_answer(), Some(true));
    // Required twice is required.
    assert_eq!(text().required(), text());
}

#[test]
fn a_type_of_its_users_own_is_required_where_it_would_take_nothing() {
    let loose = InputType::Custom(size(true));
    assert_eq!(loose.needs_answer(), Some(false));
    assert_eq!(loose.check("", None), Ok(()));
    let held = loose.required();
    let strict = InputType::Custom(size(false));
    assert_eq!(held.needs_answer(), Some(true));
    // It is held to the rule its type has without that tick, in the same
    // words, though the pattern takes spaces.
    for value in [
        "",
        " ",
        "  \n ",
        "\u{200B}",
        "12",
        "small\n12",
        "small\nlarge",
    ] {
        assert_eq!(
            held.check(value, None),
            strict.check(value, None),
            "{value:?}"
        );
    }
    assert_eq!(held.check("small\nlarge", None), Ok(()));
    assert_eq!(
        why(&held, "small\n12"),
        "must fit the type “Size”, such as small. Line 2 does not fit."
    );

    assert_eq!(strict.needs_answer(), Some(true));
    assert_eq!(strict.clone().required(), strict);
    assert_eq!(
        why(&strict, ""),
        "must fit the type “Size”, such as small. It is empty."
    );
}

#[test]
fn a_required_type_is_still_the_type_it_was() {
    let kind = text();
    assert_eq!((kind.id(), kind.name().as_str()), ("text", "Any text"));
    assert_eq!(kind.base(), &InputType::builtin(TEXT));
    assert_eq!(kind.builtin_kind(), Some(Kind::Text));
    assert!(kind.judged_here() && kind.several_lines());
    let held = InputType::Custom(size(true)).required();
    assert_eq!((held.id(), held.name().as_str()), ("custom", "Size"));
    assert_eq!(held.base(), &InputType::Custom(size(true)));
    // The rule its values are held to, for whoever checks before asking.
    assert_eq!(held.custom().as_deref(), Some(&size(false)));
    assert_eq!(text().custom(), None);
    assert_eq!(held.valid(), ["small"]);
    assert_eq!(held.invalid(), ["12"]);
    assert!(held.judged_here() && held.several_lines());
    let files = InputType::builtin("files").required();
    assert_eq!(files.files(), Some(Files::AtLeastOne));
    assert_eq!(
        InputType::builtin("file").required().files(),
        Some(Files::One)
    );
}

#[test]
fn a_required_type_says_so_in_its_rule() {
    assert_eq!(
        text().described(),
        "Any text with something to read in it: not empty, and not only spaces or line breaks. \
         It may have several lines. Fits: `Fix the login page`, `v2.4 (beta)`. Doesn't fit: an \
         empty value."
    );
    assert_eq!(text().ask(), "Enter some text. This input is required.");
    let files = InputType::builtin("files").required();
    assert!(
        files.accepts().starts_with(
            "One or more files from the computer that asks for the run, up to 100 and 1 GB in all"
        ),
        "{}",
        files.accepts()
    );
    let held = InputType::Custom(size(true)).required();
    assert_eq!(held.accepts(), InputType::Custom(size(false)).accepts());
    assert_eq!(held.described(), InputType::Custom(size(false)).described());
    assert_eq!(
        held.ask(),
        "Enter a value that fits the type “Size”, such as small."
    );
}

/// The shapes that versions from before inputs could be required read.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
enum Before {
    Builtin(String),
    Custom(CustomType),
}

#[test]
fn it_is_part_of_the_type_so_an_older_version_refuses_what_it_cannot_check() {
    let typed = TypedInput {
        var: "INPUT_NOTES".into(),
        kind: text(),
    };
    let written = serde_json::to_value(&typed).unwrap();
    assert_eq!(
        written,
        json!({ "var": "INPUT_NOTES", "type": { "required": { "builtin": "text" } } })
    );
    let held = InputType::Custom(size(true)).required();
    for kind in [text(), InputType::builtin("files").required(), held] {
        let written = serde_json::to_value(&kind).unwrap();
        assert!(serde_json::from_value::<Before>(written.clone()).is_err());
        assert_eq!(serde_json::from_value::<InputType>(written).unwrap(), kind);
    }
}

#[test]
fn a_required_type_only_a_newer_version_reads_is_refused_and_comes_through_whole() {
    let mut longer = serde_json::to_value(size(true)).unwrap();
    longer["longest"] = json!(3);
    let read = |kind: &Value| serde_json::from_value::<InputType>(kind.clone()).unwrap();
    for kind in [
        json!({ "required": { "custom": longer } }),
        json!({ "required": { "required": { "builtin": "text" } } }),
        json!({ "required": { "choice": ["small", "large"] } }),
        json!({ "required": 7 }),
        json!({ "required": { "builtin": "text" }, "longest": 3 }),
    ] {
        let t = read(&kind);
        assert_eq!(t, InputType::Newer(kind.clone()), "{kind}");
        assert_eq!(serde_json::to_value(&t).unwrap(), kind);
        assert_eq!(t.needs_answer(), None);
        assert!(!t.judged_here());
        assert!(t.check("small", None).is_err());
    }
    let named = read(&json!({ "required": { "custom": longer } }));
    assert_eq!(named.name(), "Size, from a newer version");
    // One of the app's own that this version hasn't got.
    let later = read(&json!({ "required": { "builtin": "phase_of_the_moon" } }));
    assert!(!later.judged_here());
    assert!(why(&later, "full").contains("does not know"));
    assert!(why(&later, "").contains("does not know"));
    assert_eq!(later.check_asking(""), Ok(()));
}

#[test]
fn a_command_keeps_that_an_input_is_required_and_does_not_run_without_an_answer() {
    let line = "publish \"$INPUT_NOTES\" \"$INPUT_TAG\"";
    let types = vec![
        TypedInput {
            var: "INPUT_TAG".into(),
            kind: InputType::builtin(TEXT),
        },
        TypedInput {
            var: "INPUT_NOTES".into(),
            kind: text(),
        },
    ];
    let kept = for_line(&types, line);
    assert_eq!(kept.len(), 1, "any text is what an input is without a type");
    assert_eq!(
        (kept[0].var.as_str(), &kept[0].kind),
        ("INPUT_NOTES", &text())
    );
    let with = |notes: &str| {
        vec![
            ("INPUT_NOTES".to_string(), notes.to_string()),
            ("INPUT_TAG".to_string(), String::new()),
        ]
    };
    assert_eq!(
        refusal(&kept, line, &with(" "), None).unwrap(),
        "Notes must not be left empty. It has nothing to read in it."
    );
    assert_eq!(refusal(&kept, line, &with("Fixes"), None), None);
    assert_eq!(asking_problem(&kept, line, &with("Fixes"), Os::MacOs), None);
    assert_eq!(
        asking_problem(&kept, line, &with(""), Os::MacOs)
            .unwrap()
            .why,
        "must not be left empty."
    );
    // Part of what other computers were allowed to run.
    assert_ne!(text_hash(line, &kept), text_hash(line, &[]));
}

#[test]
fn that_an_input_is_required_outlasts_the_type_it_was_said_of() {
    let any = InputType::builtin(TEXT);
    let integer = InputType::builtin("integer");
    let strict = InputType::Custom(size(false));
    let loose = InputType::Custom(size(true));
    // Another type is chosen, or the type changes in Settings.
    for between in [&integer, &strict, &loose] {
        let changed = text().with_base(between.clone());
        assert_eq!(changed.base(), between);
        assert_eq!(changed.needs_answer(), Some(true));
        assert_eq!(changed.with_base(any.clone()), text());
        // Nobody said it of this one: it was the type's own rule.
        assert_eq!(between.with_base(any.clone()), any);
    }
    // Saved, it stays with a type its user could still loosen. One of the
    // app's own that never takes an empty value goes without: it says
    // nothing more there, and an older version could not read it.
    let saved = |kind: InputType| {
        let input = TypedInput {
            var: "INPUT_NOTES".into(),
            kind,
        };
        for_line(&[input], "say $INPUT_NOTES")[0].kind.clone()
    };
    assert_eq!(saved(text().with_base(integer.clone())), integer);
    for kept in [text(), text().with_base(strict), text().with_base(loose)] {
        assert_eq!(saved(kept.clone()), kept);
    }
}
