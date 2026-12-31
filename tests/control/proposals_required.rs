//! A program proposes a command with an input that a run can't leave empty.
//! The host's user reads that before accepting, and from then on the host
//! holds every run to it.
#![cfg(unix)]

use crate::api_support::api;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::input_types::type_of;
use project_transfer::proposals::shown;
use serde_json::json;

#[test]
fn an_input_proposed_as_required_is_shown_saved_and_held_to() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    let publish = json!({"project": "garden", "name": "Publish",
        "command": "echo \"$INPUT_NOTES by $INPUT_REVIEWER\"",
        "inputs": {"NOTES": {"type": "text", "required": true}, "REVIEWER": "text"},
        "reason": "Notes are part of every release."});
    proposed(&api, json!({ "items": [publish] }));

    let r = waiting(&pair.host);
    let state = pair.host.state();
    let sheet = shown(&r, 0, &state.projects, &state.me.input_types).unwrap();
    drop(state);
    let rule = |var| type_of(&sheet.after.types, var).rule();
    let (notes, reviewer) = (rule("INPUT_NOTES"), rule("INPUT_REVIEWER"));
    assert!(notes.starts_with("Any text, required. "), "{notes}");
    assert!(reviewer.starts_with("Any text. "), "{reviewer}");
    decide(&pair.host, &r, &[0], "");
    let made = named(&pair.host, garden, "Publish").expect("the command");

    let (_, list) = api.json("/v1/commands");
    let listed = &list["commands"][0];
    assert_eq!(listed["id"], json!(made), "{list}");
    let required = |n: usize| listed["inputs"][n]["required"].clone();
    assert_eq!((required(0), required(1)), (json!(true), json!(false)));

    let run = |notes: &str| {
        let inputs = json!({"notes": notes, "reviewer": ""});
        api.run(json!({ "command": "Publish", "inputs": inputs }))
    };
    for blank in ["", " ", "\n\t\n"] {
        let (status, refused) = run(blank);
        assert_eq!(status, 400, "{blank:?}: {refused}");
        let why = refused["error"].as_str().unwrap();
        assert!(why.contains("INPUT_NOTES"), "{why}");
    }
    let (status, ran) = run("Fixes the gate");
    assert_eq!(
        (status, &ran["stdout"]),
        (200, &json!("Fixes the gate by \n"))
    );
}
