use super::*;

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn ticket() -> CustomType {
    CustomType {
        id: InputTypeId::new_v4(),
        name: "Ticket number".into(),
        pattern: r"[A-Z]{2}-\d{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: vec!["ab-1234".into()],
    }
}

const LINE: &str = "deploy --count $INPUT_COUNT --on $INPUT_DAY \"$INPUT_NOTES\"";

#[test]
fn an_input_without_a_type_takes_anything() {
    let given = env(&[
        ("INPUT_COUNT", "many"),
        ("INPUT_DAY", ""),
        ("INPUT_NOTES", "a\nb"),
    ]);
    assert_eq!(problem(&[], LINE, &given, None), None);
}

/// It ends a value for every system, so no shell could be started with it.
#[test]
fn no_value_holds_the_character_with_the_code_zero() {
    let said = "can't hold U+0000, a character that doesn't show and that no command can be \
                given. Remove it, or type the value again.";
    let any = CustomType {
        pattern: ".*".into(),
        ..ticket()
    };
    for kind in [
        InputType::builtin(TEXT),
        InputType::builtin("line"),
        InputType::builtin("ip"),
        InputType::Custom(any),
    ] {
        assert_eq!(kind.check("10.0.0.5\0", None).unwrap_err(), said);
    }
    // Nor does one of an input without a type, there or here.
    let given = env(&[("INPUT_NOTES", "a\0b")]);
    let said = format!("Notes {said}");
    assert_eq!(refusal(&[], "x $INPUT_NOTES", &given, None).unwrap(), said);
    let asking = asking_problem(&[], "x $INPUT_NOTES", &given, Os::MacOs).unwrap();
    assert_eq!(asking.to_string(), said);
}

#[test]
fn the_first_value_that_does_not_fit_is_named_without_showing_it() {
    let types = [typed("INPUT_COUNT", "integer"), typed("INPUT_DAY", "date")];
    let given = env(&[
        ("INPUT_COUNT", "12"),
        ("INPUT_DAY", "next tuesday"),
        ("INPUT_NOTES", ""),
    ]);
    let p = problem(&types, LINE, &given, None).unwrap();
    assert_eq!(p.input.var, "INPUT_DAY");
    assert_eq!(
        p.to_string(),
        "Day must be a date written as YYYY-MM-DD, such as 2026-03-09."
    );
    assert!(!p.to_string().contains("tuesday"));

    let given = env(&[
        ("INPUT_COUNT", ""),
        ("INPUT_DAY", "nope"),
        ("INPUT_NOTES", ""),
    ]);
    let p = problem(&types, LINE, &given, None).unwrap();
    assert_eq!(
        p.to_string(),
        "Count must be a whole number, such as 42. It is empty."
    );
    assert_eq!(p.why, "must be a whole number, such as 42. It is empty.");
}

#[test]
fn a_type_for_an_input_the_command_no_longer_has_checks_nothing() {
    let types = [typed("INPUT_GONE", "integer")];
    let given = env(&[
        ("INPUT_COUNT", "x"),
        ("INPUT_DAY", "x"),
        ("INPUT_NOTES", "x"),
        ("INPUT_GONE", "x"),
    ]);
    assert_eq!(problem(&types, LINE, &given, None), None);
}

#[test]
fn a_typed_input_left_without_a_value_does_not_fit() {
    let types = [typed("INPUT_COUNT", "integer")];
    let p = problem(&types, LINE, &[], None).unwrap();
    assert_eq!(p.input.var, "INPUT_COUNT");
}

#[test]
fn a_custom_type_says_its_name_and_first_example() {
    let types = [TypedInput {
        var: "INPUT_COUNT".into(),
        kind: InputType::Custom(ticket()),
    }];
    let given = env(&[("INPUT_COUNT", "ab-1234")]);
    let p = problem(&types, LINE, &given, None).unwrap();
    assert_eq!(
        p.to_string(),
        "Count must fit the type “Ticket number”, such as AB-1234."
    );
    let none = CustomType {
        valid: Vec::new(),
        ..ticket()
    };
    assert_eq!(
        InputType::Custom(none).check("x", None).unwrap_err(),
        "must fit the type “Ticket number”."
    );
}

#[test]
fn a_type_from_a_newer_version_stops_the_run_and_survives_a_round_trip() {
    let json = r#"{"var":"INPUT_COUNT","type":{"builtin":"phase_of_the_moon"}}"#;
    let t: TypedInput = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_string(&t).unwrap(), json);
    assert_eq!(t.kind.name(), "A type from a newer version");
    assert_eq!(
        t.kind.check("full", None).unwrap_err(),
        "has a type this version of Project Transfer does not know. Update Project Transfer \
         on the computer that runs the command."
    );
    assert!(t.kind.valid().is_empty() && t.kind.invalid().is_empty());
}

#[test]
fn a_computer_that_only_asks_leaves_what_it_cannot_judge_to_the_one_that_runs() {
    // A type from a newer version, which the computer that keeps the
    // command may well know.
    let newer = InputType::builtin("phase_of_the_moon");
    assert_eq!(newer.check_asking("full"), Ok(()));
    // A pattern this version can't read.
    let unreadable = InputType::Custom(CustomType {
        pattern: "(?<=a)b".into(),
        ..ticket()
    });
    assert!(unreadable.check("b", None).is_err());
    assert_eq!(unreadable.check_asking("b"), Ok(()));
    assert_eq!(unreadable.check_asking(""), Ok(()));
    // What it can judge, it does, as far as how the value is written.
    let count = InputType::builtin("integer");
    assert_eq!(
        count.check_asking("ten").unwrap_err(),
        "must be a whole number, such as 42."
    );
    let file = InputType::builtin("path");
    assert!(file.check_asking("../x").is_err());
    assert_eq!(file.check_asking("data/x"), Ok(()));

    let types = [
        typed("INPUT_PHASE", "phase_of_the_moon"),
        typed("INPUT_COUNT", "integer"),
    ];
    let line = "moon \"$INPUT_PHASE\" \"$INPUT_COUNT\"";
    let values = env(&[("INPUT_PHASE", "full"), ("INPUT_COUNT", "x")]);
    let found = asking_problem(&types, line, &values, Os::MacOs).unwrap();
    assert_eq!(found.input.var, "INPUT_COUNT");
    let values = env(&[("INPUT_PHASE", "full"), ("INPUT_COUNT", "3")]);
    assert_eq!(asking_problem(&types, line, &values, Os::MacOs), None);
    // The computer that runs it stops at the type it doesn't know.
    assert_eq!(
        problem(&types, line, &values, None).unwrap().input.var,
        "INPUT_PHASE"
    );
}

#[test]
fn types_are_stored_by_variable_with_a_custom_type_whole() {
    let t = typed("INPUT_COUNT", "integer");
    assert_eq!(
        serde_json::to_string(&t).unwrap(),
        r#"{"var":"INPUT_COUNT","type":{"builtin":"integer"}}"#
    );
    let custom = TypedInput {
        var: "INPUT_ID".into(),
        kind: InputType::Custom(ticket()),
    };
    let json = serde_json::to_string(&custom).unwrap();
    assert!(json.contains(r#""type":{"custom":{"id":""#), "{json}");
    assert!(json.contains(r#""pattern":"[A-Z]{2}-\\d{4}""#), "{json}");
    assert_eq!(serde_json::from_str::<TypedInput>(&json).unwrap(), custom);
}

#[test]
fn a_type_describes_itself_for_whoever_fills_it_in() {
    let t = InputType::builtin("integer");
    assert_eq!(t.name(), "Whole number");
    assert_eq!(t.id(), "integer");
    assert!(t.accepts().starts_with("Digits"));
    assert_eq!(t.valid()[0], "42");
    assert!(t.invalid().contains(&"4.5".to_string()));
    assert!(!t.several_lines());

    let c = InputType::Custom(ticket());
    assert_eq!(c.name(), "Ticket number");
    assert_eq!(c.id(), "custom");
    assert_eq!(c.valid(), ["AB-1234"]);
    assert_eq!(c.invalid(), ["ab-1234"]);
    assert!(InputType::builtin("json").several_lines());
    assert!(
        InputType::Custom(CustomType {
            several_lines: true,
            ..ticket()
        })
        .several_lines()
    );
}

#[test]
fn the_path_type_looks_at_the_folder_when_there_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let types = [typed("INPUT_COUNT", "path")];
    let ok = env(&[("INPUT_COUNT", "data/out.csv")]);
    assert_eq!(problem(&types, LINE, &ok, Some(dir.path())), None);
    let out = env(&[("INPUT_COUNT", "../out.csv")]);
    let p = problem(&types, LINE, &out, Some(dir.path())).unwrap();
    assert_eq!(
        p.to_string(),
        "Count must be a path in the project folder, such as data/report.csv. It steps out of \
         a folder with \"..\"."
    );
}

#[test]
fn keeps_only_the_types_of_inputs_the_command_has_in_their_order() {
    let types = vec![
        typed("INPUT_GONE", "integer"),
        typed("INPUT_DAY", "date"),
        typed("INPUT_COUNT", "integer"),
        typed("INPUT_NOTES", "text"),
        typed("INPUT_DAY", "email"),
    ];
    assert_eq!(
        for_line(&types, LINE),
        [typed("INPUT_COUNT", "integer"), typed("INPUT_DAY", "date")]
    );
}

#[test]
fn finds_the_type_of_an_input() {
    let types = [typed("INPUT_DAY", "date")];
    assert_eq!(of(&types, "INPUT_DAY"), Some(&InputType::builtin("date")));
    assert_eq!(of(&types, "INPUT_COUNT"), None);
}

#[test]
fn only_the_file_types_take_files() {
    assert_eq!(InputType::builtin("file").files(), Some(Files::One));
    assert_eq!(InputType::builtin("files").files(), Some(Files::Any));
    for b in BUILTINS.iter().filter(|b| !b.id.starts_with("file")) {
        assert_eq!(InputType::builtin(b.id).files(), None, "{}", b.id);
    }
    assert_eq!(InputType::builtin("from a newer version").files(), None);
}
