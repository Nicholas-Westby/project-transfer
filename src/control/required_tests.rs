//! Inputs that must have an answer, as a program finds them in the list
//! and as it is told of one it left empty.

use super::typed_tests::{given, report, ticket, typed, why};
use super::*;
use crate::input_types::{CustomType, InputType};
use serde_json::json;

/// The report with notes that must have something in them, a ticket whose
/// type would take nothing and shots that need at least one file.
fn stricter() -> Offered {
    let mut o = report();
    let InputType::Custom(ticket) = ticket() else {
        unreachable!()
    };
    let loose = CustomType {
        allow_empty: true,
        ..ticket
    };
    o.command.line = "report $INPUT_TICKET \"$INPUT_NOTES\" \"$INPUT_SHOTS\"".into();
    o.command.input_types = vec![
        typed("INPUT_TICKET", InputType::Custom(loose).required()),
        typed("INPUT_NOTES", InputType::builtin("text").required()),
        typed("INPUT_SHOTS", InputType::builtin("files").required()),
    ];
    o
}

#[test]
fn an_input_that_must_have_an_answer_is_listed_as_one() {
    let shown = listed(&stricter());
    let [ticket, notes, shots] = [0, 1, 2].map(|n| shown["inputs"][n].clone());
    for (input, kind) in [(&ticket, "custom"), (&notes, "text"), (&shots, "files")] {
        assert_eq!(input["type"], kind);
        assert_eq!(input["required"], true, "{kind}");
    }
    // The rule in parts says the same as `required`.
    assert_eq!(ticket["allow_empty"], false);
    assert_eq!(
        ticket["accepts"],
        "Text that fits the pattern [A-Z]{2}-[0-9]{4}, upper and lower case told apart. One \
         line, not empty."
    );
    assert_eq!(notes["invalid"], json!([""]));
    assert!(
        shots["accepts"]
            .as_str()
            .unwrap()
            .starts_with("One or more files"),
        "{shots}"
    );
    assert_eq!(shots["max_files"], 100);
}

#[test]
fn a_required_input_without_an_answer_is_refused_before_anything_is_asked() {
    let ask = |v| inputs_for(&stricter().command, &given(v));
    let why = |v| {
        let reply = ask(v).unwrap_err();
        assert_eq!(reply.status, 400);
        let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
        body["error"].as_str().unwrap().to_string()
    };
    let dir = tempfile::tempdir().unwrap();
    let shot = dir.path().join("login.png");
    std::fs::write(&shot, b"png").unwrap();
    let shot = shot.to_str().unwrap();
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": "", "shots": [shot] })),
        "The value for INPUT_NOTES must not be left empty. GET /v1/commands?command=<its name or id> lists what each \
         input takes."
    );
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": " \n", "shots": [shot] })),
        "The value for INPUT_NOTES must not be left empty. It has nothing to read in it. GET \
         /v1/commands?command=<its name or id> lists what each input takes."
    );
    assert_eq!(
        why(json!({ "ticket": "", "notes": "Fixes", "shots": [shot] })),
        "The value for INPUT_TICKET must fit the type “Ticket number”, such as AB-1234. It is \
         empty. GET /v1/commands?command=<its name or id> lists what each input takes."
    );
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": "Fixes", "shots": [] })),
        "`Report` didn't run: the files given for it can't be sent. INPUT_SHOTS: It needs at \
         least one file."
    );
    // Left out, each says what to give.
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": "Fixes" })),
        "`Report` needs files: give a list of the full paths of one or more on this computer, \
         as INPUT_SHOTS under \"inputs\"."
    );
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": "Fixes", "shots": 3 })),
        "The value for INPUT_SHOTS must be a list of full paths of files on this computer, at \
         least one."
    );
    let got = ask(json!({ "ticket": "AB-1234", "notes": "Fixes", "shots": [shot] })).unwrap();
    assert_eq!(got.files.len(), 1);
}

#[test]
fn an_input_that_may_be_empty_still_has_to_be_named() {
    assert_eq!(
        why(json!({ "day": "2026-03-09", "ticket": "AB-1234" })),
        "`Report` needs a value for INPUT_NOTES. Give it under \"inputs\", or \"\" to leave it \
         empty."
    );
    assert_eq!(
        why(json!({ "ticket": "AB-1234", "notes": "" })),
        "`Report` needs a value for INPUT_DAY. Give it under \"inputs\"."
    );
}
