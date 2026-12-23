use super::*;

fn fits(id: &str, value: &str) -> bool {
    find(id).unwrap().check(value, None).is_ok()
}

fn reason(id: &str, value: &str) -> String {
    find(id).unwrap().check(value, None).unwrap_err()
}

#[test]
fn every_example_is_what_its_list_says() {
    for t in BUILTINS {
        for v in t.valid {
            assert!(t.check(v, None).is_ok(), "{} should take {v:?}", t.id);
        }
        for v in t.invalid {
            assert!(t.check(v, None).is_err(), "{} should refuse {v:?}", t.id);
        }
    }
}

#[test]
fn every_type_lists_examples_of_both_kinds() {
    for t in BUILTINS {
        assert!(!t.valid.is_empty(), "{} lists nothing that fits", t.id);
        // Nothing fails to be any text.
        assert_eq!(t.invalid.is_empty(), t.kind == Kind::Text, "{}", t.id);
    }
}

#[test]
fn ids_and_names_are_told_apart() {
    for (i, a) in BUILTINS.iter().enumerate() {
        for b in &BUILTINS[i + 1..] {
            assert_ne!(a.id, b.id);
            assert_ne!(a.name, b.name);
        }
    }
    assert!(find("no such type").is_none());
}

#[test]
fn any_text_takes_anything() {
    for v in ["", " ", "one\ntwo", "\"quoted\" $(x) `y`", "  padded  "] {
        assert!(fits("text", v), "{v:?}");
    }
}

#[test]
fn every_other_type_refuses_nothing_and_says_so() {
    for t in BUILTINS.iter().filter(|t| t.kind != Kind::Text) {
        assert_eq!(t.check("", None).unwrap_err(), "It is empty.", "{}", t.id);
    }
}

#[test]
fn only_any_text_and_json_take_several_lines() {
    for t in BUILTINS {
        let takes = matches!(t.kind, Kind::Text | Kind::Json);
        assert_eq!(t.several_lines(), takes, "{}", t.id);
        if !takes {
            let two = format!("{}\n{}", t.valid[0], t.valid[0]);
            assert_eq!(
                t.check(&two, None).unwrap_err(),
                "It has more than one line.",
                "{}",
                t.id
            );
        }
    }
    assert!(fits("json", "{\n  \"a\": [1,\n 2]\n}"));
}

#[test]
fn one_line_keeps_its_spaces_but_nothing_that_ends_a_line() {
    assert!(fits("line", "  two words  "));
    assert!(fits("line", "a\tb"));
    // What a program that reads line by line may split on.
    for v in [
        "a\rb",
        "a\u{0B}b",
        "a\u{0C}b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        assert_eq!(reason("line", v), "It has more than one line.", "{v:?}");
        assert_eq!(reason("name", v), "It has more than one line.", "{v:?}");
    }
}

#[test]
fn one_line_is_something_to_read() {
    assert_eq!(reason("line", "   "), "It has nothing to read in it.");
    assert_eq!(reason("line", "\t"), "It has nothing to read in it.");
    // A zero-width space shows no more than a plain one does.
    assert_eq!(reason("line", "\u{200B}"), "It has nothing to read in it.");
    // No program gets a value with one of these in it.
    assert_eq!(
        reason("line", "a\0b"),
        "It has a character that can't be shown."
    );
    assert_eq!(
        reason("line", "a\u{1B}[31mb"),
        "It has a character that can't be shown."
    );
}

#[test]
fn a_space_around_a_value_is_named() {
    for id in [
        "integer", "number", "boolean", "date", "email", "url", "ip", "name",
    ] {
        let t = find(id).unwrap();
        let padded = format!(" {}", t.valid[0]);
        assert_eq!(
            t.check(&padded, None).unwrap_err(),
            "It has a space at the start or the end.",
            "{id}"
        );
        let padded = format!("{}\t", t.valid[0]);
        assert!(t.check(&padded, None).is_err(), "{id}");
    }
}

#[test]
fn true_or_false_only_in_small_letters() {
    assert!(fits("boolean", "true") && fits("boolean", "false"));
    for v in ["TRUE", "False", "yes", "no", "0", "1", "t"] {
        assert!(!fits("boolean", v), "{v}");
    }
}

/// The value is the file's place on the computer that asks, which may run
/// either kind of system; that computer says whether the path is one there.
#[test]
fn a_file_is_named_by_its_full_path_on_either_kind_of_system() {
    for id in ["file", "files"] {
        for v in [
            "/home/me/pr.md",
            "C:\\Users\\me\\pr.md",
            "C:/Users/me/pr.md",
            "\\\\server\\share\\pr.md",
        ] {
            assert!(fits(id, v), "{id} should take {v:?}");
        }
        for v in ["pr.md", "~/pr.md", "./pr.md", "C:pr.md", "shots/a.png"] {
            assert_eq!(
                reason(id, v),
                "It isn't a full path: give it from the top of the disk.",
                "{id} {v:?}"
            );
        }
    }
}

/// Also one that reads a space as part of what it takes, as a path does.
#[test]
fn no_type_but_any_text_takes_a_value_with_nothing_to_read_in_it() {
    let text = |t: &&Builtin| matches!(t.kind, Kind::Text | Kind::Files);
    for t in BUILTINS.iter().filter(|t| !text(t)) {
        for blank in ["", " ", "\t", "\u{A0}\u{3000}", "\u{200B}\u{FEFF}"] {
            assert!(t.check(blank, None).is_err(), "{} {blank:?}", t.id);
        }
    }
}
