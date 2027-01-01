use super::*;
use crate::input_types::InputType;

fn typed(var: &str, kind: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(kind),
    }
}

fn before() -> CommandText {
    CommandText {
        confirm: false,
        minimum_s: None,
        local: Default::default(),
        label: "API token".into(),
        line: "./token.sh \"$INPUT_ENV\" \"$INPUT_TTL\"".into(),
        description: "Prints a token.".into(),
        types: vec![typed("INPUT_ENV", "name"), typed("INPUT_TTL", "integer")],
    }
}

#[test]
fn a_change_gives_only_the_parts_it_names() {
    let change = Change {
        description: Some("Prints a token for staging.".into()),
        ..Default::default()
    };
    let now = after(&before(), &change);
    assert_eq!(now.description, "Prints a token for staging.");
    assert_eq!(
        (now.label.as_str(), now.line.as_str()),
        ("API token", before().line.as_str())
    );
    assert_eq!(now.types, before().types);
}

#[test]
fn types_go_with_inputs_the_new_text_drops_and_named_ones_change() {
    let change = Change {
        line: Some("./token.sh \"$INPUT_ENV\" \"$INPUT_SCOPE\"".into()),
        types: vec![typed("INPUT_SCOPE", "line"), typed("INPUT_ENV", "text")],
        ..Default::default()
    };
    let now = after(&before(), &change);
    // ENV was given "any text", which is no type at all; TTL is gone.
    assert_eq!(now.types, vec![typed("INPUT_SCOPE", "line")]);
}

#[test]
fn the_hash_changes_with_every_part_the_sheet_shows() {
    let base = shown_hash(&before());
    assert_eq!(base, shown_hash(&before()));
    let mut other = before();
    other.label.push('!');
    assert_ne!(shown_hash(&other), base);
    let mut other = before();
    other.description.clear();
    assert_ne!(shown_hash(&other), base);
    let mut other = before();
    other.types.pop();
    assert_ne!(shown_hash(&other), base);
    let mut other = before();
    other.line.push(' ');
    assert_ne!(shown_hash(&other), base);
}

#[test]
fn each_line_is_marked_by_how_it_fares() {
    let was = "cd app\nmake deps\nmake test";
    let now = "cd app\nmake deps --locked\nmake test\nmake lint";
    let marks = line_marks(was, now);
    assert_eq!(
        marks,
        vec![
            (Mark::Same, "cd app".to_string()),
            (Mark::Removed, "make deps".to_string()),
            (Mark::Added, "make deps --locked".to_string()),
            (Mark::Same, "make test".to_string()),
            (Mark::Added, "make lint".to_string()),
        ]
    );
}

#[test]
fn a_new_last_line_end_is_no_change_of_its_own() {
    let marks = line_marks("make", "make\nmake test");
    let want = [(Mark::Same, "make"), (Mark::Added, "make test")];
    let want: Vec<(Mark, String)> = want.iter().map(|(m, t)| (*m, t.to_string())).collect();
    assert_eq!(marks, want);
}
