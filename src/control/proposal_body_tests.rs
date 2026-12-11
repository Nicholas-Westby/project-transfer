use super::*;
use serde_json::json;

fn read(v: Value) -> Result<ProposalBody, String> {
    ProposalBody::read(&serde_json::to_vec(&v).unwrap()).map_err(|r| {
        assert_eq!(r.status, 400);
        let body: Value = serde_json::from_slice(&r.body).unwrap();
        body["error"].as_str().unwrap().to_string()
    })
}

#[test]
fn a_new_command_reads_with_its_inputs_by_their_variables() {
    let body = read(json!({
        "computer": "Desktop",
        "items": [{
            "project": "garden-planner",
            "name": "Tag release",
            "command": "git tag \"$INPUT_TAG\" && git push origin \"$INPUT_TAG\"",
            "inputs": {"TAG": "line", "INPUT_REMOTE": "Release tag"},
            "note": "So I can tag releases once the tests pass."
        }]
    }))
    .unwrap();
    assert_eq!(body.computer.as_deref(), Some("Desktop"));
    let item = &body.items[0];
    assert_eq!(item.project, "garden-planner");
    assert_eq!(item.note, "So I can tag releases once the tests pass.");
    let WhatBody::New {
        name,
        inputs,
        description,
        ..
    } = &item.what
    else {
        panic!("{:?}", item.what)
    };
    assert_eq!((name.as_str(), description.as_str()), ("Tag release", ""));
    let want = [("INPUT_REMOTE", "Release tag"), ("INPUT_TAG", "line")];
    let got: Vec<(&str, &str)> = inputs
        .iter()
        .map(|(v, t)| (v.as_str(), t.as_str()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn a_change_names_its_command_and_says_what_changed() {
    let body = read(json!({"items": [{
        "project": "garden-planner",
        "change": "API token",
        "command": "./scripts/token.sh --ttl 15m \"$INPUT_ENVIRONMENT\"",
        "note": "Tokens last 15 minutes now."
    }]}))
    .unwrap();
    assert_eq!(body.computer, None);
    let WhatBody::Change {
        change,
        name,
        command,
        ..
    } = &body.items[0].what
    else {
        panic!()
    };
    assert_eq!(
        (change.as_str(), name, command.is_some()),
        ("API token", &None, true)
    );
    let said = read(json!({"items": [{"project": "p", "change": "API token", "command": "x"}]}));
    let said = said.unwrap_err();
    assert!(said.starts_with("items[0]: There is no note."), "{said}");
    assert!(said.ends_with("GET /v1/help shows a proposal."), "{said}");
}

#[test]
fn pull_files_takes_nothing_but_its_project_and_a_note() {
    let body = read(json!({"items": [{"project": "p", "pull_files": true}]})).unwrap();
    assert_eq!(body.items[0].what, WhatBody::PullFiles);
    let said = read(json!({"items": [{"project": "p", "pull_files": true, "name": "x"}]}));
    assert!(said.unwrap_err().contains("give it no \"name\""));
    let said = read(json!({"items": [{"project": "p", "pull_files": true, "change": "x"}]}));
    assert!(said.unwrap_err().contains("not both"));
    let said = read(json!({"items": [{"project": "p", "pull_files": false}]}));
    assert!(said.unwrap_err().contains("true or left out"));
}

#[test]
fn what_is_wrong_is_said_with_the_item_it_is_in() {
    let said = read(json!({"items": [{"project": "p", "name": "Lint"}]})).unwrap_err();
    assert!(
        said.contains("needs a \"name\" and a \"command\""),
        "{said}"
    );
    let said = read(json!({"items": [{"project": "p", "label": "x", "command": "y"}]}));
    let said = said.unwrap_err();
    assert!(said.contains("unknown field `label`"), "{said}");
    let said = read(json!({"items": [
        {"project": "p", "name": "Lint", "command": "make lint"},
        {"project": " ", "name": "Test", "command": "make test"}
    ]}))
    .unwrap_err();
    assert!(said.starts_with("items[1]: Say which project"), "{said}");
    let said = read(json!({"items": [{"project": "p", "name": "Bell", "command": "echo \u{7}"}]}));
    assert!(said.unwrap_err().contains("U+0007"));
}

#[test]
fn a_proposal_holds_one_to_ten_items() {
    assert!(read(json!({"items": []})).unwrap_err().contains("no items"));
    let one = json!({"project": "p", "name": "Lint", "command": "make lint"});
    let eleven: Vec<Value> = (0..11).map(|_| one.clone()).collect();
    let said = read(json!({"items": eleven})).unwrap_err();
    assert!(
        said.contains("has 11 items, and one holds at most 10"),
        "{said}"
    );
    assert!(
        read(json!({"computer": "x"}))
            .unwrap_err()
            .contains("missing field `items`")
    );
    assert!(
        read(json!([1]))
            .unwrap_err()
            .starts_with("The body isn't JSON")
    );
}

#[test]
fn an_input_is_named_as_the_command_names_it() {
    let item = |inputs: Value| json!({"items": [{"project": "p", "name": "n", "command": "c", "inputs": inputs}]});
    let said = read(item(json!({"my tag": "line"}))).unwrap_err();
    assert!(
        said.contains("`my tag`, which isn't an input's name"),
        "{said}"
    );
    let said = read(item(json!({"TAG": 3}))).unwrap_err();
    assert!(said.contains("gives INPUT_TAG no type"), "{said}");
    let said = read(item(json!({"TAG": "line", "INPUT_TAG": "name"}))).unwrap_err();
    assert!(said.contains("a type twice"), "{said}");
}
