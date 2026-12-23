//! Types a newer version of the app wrote in a shape this one can't read.
//! They come through whole, and nothing runs with them here.

use super::*;
use crate::model::Command;
use serde_json::json;

const NOT_RUN: &str = "has a type this version of Project Transfer does not know. Update \
     Project Transfer on the computer that runs the command.";

fn read(kind: serde_json::Value) -> TypedInput {
    serde_json::from_value(json!({ "var": "INPUT_SIZE", "type": kind })).unwrap()
}

/// A custom type with a rule this version has never heard of.
fn longer_custom() -> serde_json::Value {
    json!({ "custom": {
        "id": "00000000-0000-0000-0000-000000000009",
        "name": "Size",
        "pattern": "[a-z]+",
        "longest": 3,
    }})
}

#[test]
fn a_kind_of_type_added_later_comes_through_whole() {
    let kind = json!({ "choice": ["small", "large"] });
    let t = read(kind.clone());
    assert_eq!(t.kind, InputType::Newer(kind.clone()));
    assert_eq!(
        serde_json::to_value(&t).unwrap(),
        json!({ "var": "INPUT_SIZE", "type": kind })
    );
    // Not a name the control API's help gives a meaning.
    assert_eq!(t.kind.id(), "unknown");
    assert_eq!(t.kind.name(), "A type from a newer version");
    assert!(t.kind.valid().is_empty() && t.kind.invalid().is_empty());
}

#[test]
fn a_custom_type_with_more_to_it_is_not_read_as_one_without() {
    let t = read(longer_custom());
    assert_eq!(t.kind, InputType::Newer(longer_custom()));
    assert_eq!(serde_json::to_value(&t).unwrap()["type"], longer_custom());
    // Not `custom`: a program would look for the rule in parts, which
    // this version can't give in full.
    assert_eq!(t.kind.id(), "unknown");
    assert_eq!(t.kind.name(), "Size, from a newer version");
    // "large" fits the pattern, and the rule this version can't read may
    // be the one that refuses it.
    assert_eq!(t.kind.check("large", None).unwrap_err(), NOT_RUN);
}

#[test]
fn nothing_runs_here_with_a_type_this_version_cannot_read() {
    let line = "resize $INPUT_SIZE";
    let env = vec![("INPUT_SIZE".to_string(), "small".to_string())];
    for kind in [json!({ "choice": ["small"] }), longer_custom(), json!(7)] {
        let types = vec![read(kind)];
        let p = problem(&types, line, &env, None).unwrap();
        assert_eq!(p.why, NOT_RUN);
        // A computer that only asks leaves it to the one that runs it.
        assert_eq!(asking_problem(&types, line, &env, Os::MacOs), None);
        assert!(!types[0].kind.judged_here());
        // The text still has the input, so its type stays with it.
        assert_eq!(for_line(&types, line), types);
    }
}

#[test]
fn a_command_with_such_a_type_still_reads_and_is_written_as_it_came() {
    let sent = json!({
        "id": "00000000-0000-0000-0000-000000000001",
        "label": "Resize",
        "line": "resize $INPUT_SIZE",
        "description": "",
        "input_types": [{ "var": "INPUT_SIZE", "type": { "choice": ["small", "large"] } }],
        "created_on": "MacOs",
        "updated_at_ms": 5,
        "deleted": false,
    });
    let c: Command = serde_json::from_value(sent.clone()).unwrap();
    assert_eq!(c.input_types.len(), 1);
    let written = serde_json::to_value(&c).unwrap();
    assert_eq!(written["input_types"], sent["input_types"]);
}

#[test]
fn the_types_this_version_writes_read_back_as_they_were() {
    let custom = CustomType {
        id: InputTypeId::new_v4(),
        name: "Size".into(),
        pattern: "[a-z]+".into(),
        ignore_case: true,
        several_lines: false,
        allow_empty: false,
        valid: vec!["small".into()],
        invalid: Vec::new(),
    };
    for kind in [
        InputType::builtin("integer"),
        InputType::builtin("phase_of_the_moon"),
        InputType::Custom(custom),
    ] {
        let written = serde_json::to_value(&kind).unwrap();
        assert_eq!(serde_json::from_value::<InputType>(written).unwrap(), kind);
    }
    assert_eq!(
        serde_json::to_value(InputType::builtin("integer")).unwrap(),
        json!({ "builtin": "integer" })
    );
}
