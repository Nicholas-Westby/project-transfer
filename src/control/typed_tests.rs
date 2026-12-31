use super::*;
use crate::input_types::{CustomType, InputType, InputTypeId, TypedInput};
use crate::model::Os;
use serde_json::json;
use uuid::Uuid;

pub(super) fn typed(var: &str, kind: InputType) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind,
    }
}

pub(super) fn ticket() -> InputType {
    InputType::Custom(CustomType {
        id: InputTypeId::from_u128(9),
        name: "Ticket number".into(),
        pattern: "[A-Z]{2}-[0-9]{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: vec!["ab-1234".into()],
    })
}

/// A report that takes a day, a ticket and free notes.
pub(super) fn report() -> Offered {
    Offered {
        computer: Uuid::from_u128(1),
        computer_name: "Host".into(),
        command: RemoteCommand {
            gated: false,
            project: Uuid::from_u128(10),
            project_name: "garden".into(),
            id: Uuid::from_u128(100),
            label: "Report".into(),
            line: "report $INPUT_DAY $INPUT_TICKET \"$INPUT_NOTES\"".into(),
            description: String::new(),
            input_types: vec![
                typed("INPUT_DAY", InputType::builtin("date")),
                typed("INPUT_TICKET", ticket()),
            ],
            os: Os::Linux,
            builtin: None,
            app: None,
            chain: None,
        },
    }
}

pub(super) fn given(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    v.as_object().unwrap().clone()
}

pub(super) fn why(v: serde_json::Value) -> String {
    let reply = inputs_for(&report().command, &given(v)).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 400);
    body["error"].as_str().unwrap().to_string()
}

#[test]
fn each_input_is_listed_with_its_type_and_values_that_fit_and_do_not() {
    let listed = listed(&report());
    assert_eq!(
        listed["inputs"],
        json!([
            {
                "name": "INPUT_DAY",
                "label": "Day",
                "type": "date",
                "type_name": "Date",
                "required": true,
                "accepts": "A day of the calendar written as YYYY-MM-DD: four digits for the \
                            year, two for the month and two for the day.",
                "valid": ["2026-03-09", "2024-02-29"],
                "invalid": ["2026-3-9", "09/03/2026", "2026-02-30", "tomorrow"],
            },
            {
                "name": "INPUT_TICKET",
                "label": "Ticket",
                "type": "custom",
                "type_name": "Ticket number",
                "required": true,
                "accepts": "Text that fits the pattern [A-Z]{2}-[0-9]{4}, upper and lower case \
                            told apart. One line, not empty.",
                "valid": ["AB-1234"],
                "invalid": ["ab-1234"],
                // The rule as a program can apply it itself.
                "pattern": "[A-Z]{2}-[0-9]{4}",
                "ignore_case": false,
                "several_lines": false,
                "allow_empty": false,
            },
            {
                "name": "INPUT_NOTES",
                "label": "Notes",
                "type": "text",
                "type_name": "Any text",
                "required": false,
                "accepts": "Anything at all. It may be empty or have several lines.",
                "valid": ["Fix the login page", "v2.4 (beta)"],
                "invalid": [],
            },
        ])
    );
}

#[test]
fn values_that_fit_their_types_go_through_as_given() {
    let values = inputs_for(
        &report().command,
        &given(json!({ "day": "2026-03-09", "ticket": "AB-1234", "notes": "" })),
    )
    .unwrap()
    .values;
    assert_eq!(
        values,
        [
            ("INPUT_DAY".to_string(), "2026-03-09".to_string()),
            ("INPUT_TICKET".to_string(), "AB-1234".to_string()),
            ("INPUT_NOTES".to_string(), String::new()),
        ]
    );
}

#[test]
fn a_value_that_does_not_fit_its_type_is_said_before_anything_is_asked() {
    assert_eq!(
        why(json!({ "day": "9 March", "ticket": "AB-1234", "notes": "" })),
        "The value for INPUT_DAY must be a date written as YYYY-MM-DD, such as 2026-03-09. \
         GET /v1/commands?command=<its name or id> lists what each input takes."
    );
    assert_eq!(
        why(json!({ "day": "2026-02-30", "ticket": "AB-1234", "notes": "" })),
        "The value for INPUT_DAY must be a date written as YYYY-MM-DD, such as 2026-03-09. \
         There is no such day. GET /v1/commands?command=<its name or id> lists what each input takes."
    );
    assert_eq!(
        why(json!({ "day": "2026-03-09", "ticket": "", "notes": "" })),
        "The value for INPUT_TICKET must fit the type “Ticket number”, such as AB-1234. It is \
         empty. GET /v1/commands?command=<its name or id> lists what each input takes."
    );
    // What was sent is not sent back: a log of answers must not hold it.
    assert!(
        !why(json!({ "day": "hunter2", "ticket": "AB-1234", "notes": "" })).contains("hunter2")
    );
}

#[test]
fn a_type_this_version_does_not_know_is_left_to_the_computer_that_runs_it() {
    let mut o = report();
    o.command.line = "moon \"$INPUT_PHASE\"".into();
    o.command.input_types = vec![typed(
        "INPUT_PHASE",
        InputType::builtin("phase_of_the_moon"),
    )];
    let values = inputs_for(&o.command, &given(json!({ "phase": "full" })));
    let values = values.unwrap().values;
    assert_eq!(values, [("INPUT_PHASE".to_string(), "full".to_string())]);
    let shown = listed(&o);
    assert_eq!(shown["inputs"][0]["type"], "phase_of_the_moon");
    assert_eq!(
        shown["inputs"][0]["type_name"],
        "A type from a newer version"
    );
    // Neither true nor false: this version can't tell.
    assert_eq!(shown["inputs"][0]["required"], json!(null));
}

#[test]
fn a_custom_type_with_more_to_it_than_this_version_reads_is_not_listed_as_one() {
    // `custom` promises the rule in parts, and this version can't give
    // the part a newer one added.
    let longer = json!({ "custom": {
        "id": "00000000-0000-0000-0000-000000000009",
        "name": "Size",
        "pattern": "[a-z]+",
        "longest": 3,
    }});
    let mut o = report();
    o.command.line = "resize \"$INPUT_SIZE\"".into();
    o.command.input_types =
        vec![serde_json::from_value(json!({ "var": "INPUT_SIZE", "type": longer })).unwrap()];
    let shown = listed(&o);
    let input = shown["inputs"][0].as_object().unwrap();
    assert_eq!(input["type"], "unknown");
    assert_eq!(input["type_name"], "Size, from a newer version");
    assert!(!input.contains_key("pattern") && !input.contains_key("allow_empty"));
    // "enormous" may be what the part it can't read refuses: the other
    // computer says.
    assert!(inputs_for(&o.command, &given(json!({ "size": "enormous" }))).is_ok());
}

#[test]
fn a_path_is_judged_here_by_how_it_is_written_only() {
    let mut o = report();
    o.command.line = "cat \"$INPUT_FILE\"".into();
    o.command.input_types = vec![typed("INPUT_FILE", InputType::builtin("path"))];
    let ask = |v| inputs_for(&o.command, &given(v));
    // The folder is on the computer that runs the command, which looks there.
    assert!(ask(json!({ "file": "data/report.csv" })).is_ok());
    let reply = ask(json!({ "file": "../report.csv" })).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(
        body["error"],
        "The value for INPUT_FILE must be a path in the project folder, such as \
         data/report.csv. It steps out of a folder with \"..\". GET /v1/commands?command=<its name or id> lists what \
         each input takes."
    );
}
