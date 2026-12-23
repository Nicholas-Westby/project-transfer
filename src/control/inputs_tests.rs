//! What a program gives for a chain. A command's inputs are tested with
//! the list (`commands_tests`, `typed_tests`).

use super::*;
use crate::chain::testing::{chain, command, group, step};
use crate::chain::{Outline, Shown};
use crate::model::{Command, Os};
use crate::protocol::RemoteCommand;
use serde_json::json;
use uuid::Uuid;

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// Tags a release, then publishes it under the same tag with its notes.
fn release() -> RemoteCommand {
    let mut tag = command(1, "Tag", "git tag \"$INPUT_TAG\"");
    tag.input_types = vec![typed("INPUT_TAG", "name")];
    let line = "gh release create \"$INPUT_TAG\" -F \"$INPUT_NOTES\"";
    let mut publish = command(2, "Publish", line);
    publish.input_types = vec![typed("INPUT_NOTES", "file")];
    let steps: crate::chain::Chain<Command> = chain([step(tag), group("Ship", [step(publish)])]);
    offered(steps.shown())
}

fn offered(chain: crate::chain::Chain<Shown>) -> RemoteCommand {
    let outline = Outline {
        stamp: "ff".into(),
        chain,
    };
    RemoteCommand {
        gated: false,
        project: Uuid::from_u128(10),
        project_name: "garden".into(),
        id: Uuid::from_u128(100),
        label: "Release".into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        os: Os::Linux,
        builtin: None,
        chain: Some(outline),
    }
}

fn given(v: serde_json::Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn why(c: &RemoteCommand, v: serde_json::Value) -> String {
    let reply = inputs_for(c, &given(v)).unwrap_err();
    assert_eq!(reply.status, 400);
    let body: Value = serde_json::from_slice(&reply.body).unwrap();
    body["error"].as_str().unwrap().to_string()
}

fn pairs(values: &[(String, String)]) -> Vec<(&str, &str)> {
    let each = values.iter();
    each.map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

#[test]
fn a_bare_name_goes_to_every_step_that_asks_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("notes.md");
    std::fs::write(&notes, "# Fixes\n").unwrap();
    let notes = notes.to_str().unwrap();
    let got = inputs_for(
        &release(),
        &given(json!({"INPUT_TAG": "v1", "notes": notes})),
    )
    .unwrap();
    assert_eq!(
        pairs(&got.values),
        [
            ("1.INPUT_TAG", "v1"),
            ("2.1.INPUT_TAG", "v1"),
            ("2.1.INPUT_NOTES", "")
        ]
    );
    assert_eq!(got.files.len(), 1);
    assert_eq!(got.files[0].var, "2.1.INPUT_NOTES");
    // Given for one step as well, that step has its own.
    let given = given(json!({"tag": "v1", "2.1.TAG": "v2", "NOTES": notes}));
    let got = inputs_for(&release(), &given).unwrap();
    assert_eq!(
        pairs(&got.values)[..2],
        [("1.INPUT_TAG", "v1"), ("2.1.INPUT_TAG", "v2")]
    );
}

#[test]
fn what_is_wrong_names_the_step_it_is_for() {
    assert_eq!(
        why(&release(), json!({"1.INPUT_TAG": "v1"})),
        "`Release` needs a value for 2.1.INPUT_TAG. Give it under \"inputs\", or \"\" to leave it \
         empty."
    );
    assert_eq!(
        why(&release(), json!({"INPUT_TAG": "v1"})),
        "`Release` needs a file: give its full path on this computer, as 2.1.INPUT_NOTES under \
         \"inputs\"."
    );
    assert_eq!(
        why(&release(), json!({"2.INPUT_TAG": "v1"})),
        "`Release` has no input named `2.INPUT_TAG`. Its inputs: 1.INPUT_TAG, 2.1.INPUT_TAG, \
         2.1.INPUT_NOTES."
    );
    assert_eq!(
        why(&release(), json!({"1.TAG": "v1", "1.INPUT_TAG": "v2"})),
        "1.INPUT_TAG is given twice, as `1.INPUT_TAG` and `1.TAG`. Give it once."
    );
    let unfit = why(
        &release(),
        json!({"TAG": "v 1", "NOTES": "/no/such/notes.md"}),
    );
    assert!(
        unfit.starts_with("The value for 1.INPUT_TAG must be a simple name"),
        "{unfit}"
    );
}

/// To a shell two steps' `INPUT_Tag` and `INPUT_TAG` are two variables, and
/// one name in neither spelling could mean either.
#[test]
fn a_name_that_could_mean_two_variables_is_asked_about() {
    let steps: crate::chain::Chain<Command> = chain([
        step(command(1, "One", "echo $INPUT_Tag")),
        step(command(2, "Two", "echo $INPUT_TAG")),
    ]);
    let c = offered(steps.shown());
    assert_eq!(
        why(&c, json!({"tag": "v1"})),
        "`Release` has several inputs that `tag` could be: 1.INPUT_Tag, 2.INPUT_TAG. Name the \
         one you mean exactly."
    );
    // With its step said, any case will do.
    let got = inputs_for(&c, &given(json!({"1.tag": "a", "2.tag": "b"}))).unwrap();
    assert_eq!(
        pairs(&got.values),
        [("1.INPUT_Tag", "a"), ("2.INPUT_TAG", "b")]
    );
}

#[test]
fn a_chain_that_asks_for_nothing_is_given_nothing() {
    let steps: crate::chain::Chain<Command> = chain([step(command(1, "Build", "make"))]);
    let c = offered(steps.shown());
    assert_eq!(
        inputs_for(&c, &Map::new()).unwrap(),
        Given {
            values: Vec::new(),
            files: Vec::new()
        }
    );
    assert_eq!(
        why(&c, json!({"INPUT_TAG": "v1"})),
        "`Release` has no input named `INPUT_TAG`. It takes no inputs."
    );
}

#[test]
fn a_required_input_is_required_in_each_step_that_says_so() {
    let line = "say \"$INPUT_NOTES\"";
    let mut second = command(2, "Two", line);
    second.input_types = vec![TypedInput {
        var: "INPUT_NOTES".into(),
        kind: InputType::builtin("text").required(),
    }];
    let steps: crate::chain::Chain<Command> = chain([step(command(1, "One", line)), step(second)]);
    let c = offered(steps.shown());
    assert_eq!(
        why(&c, json!({ "NOTES": "" })),
        "The value for 2.INPUT_NOTES must not be left empty. GET /v1/commands lists what each \
         input takes."
    );
    let got = inputs_for(&c, &given(json!({ "1.NOTES": "", "2.NOTES": "Fixes" }))).unwrap();
    assert_eq!(
        pairs(&got.values),
        [("1.INPUT_NOTES", ""), ("2.INPUT_NOTES", "Fixes")]
    );
    let listed = super::super::chains::inputs_listed(&c.chain.unwrap().chain);
    let required: Vec<&Value> = listed.iter().map(|i| &i["required"]).collect();
    assert_eq!(required, [&json!(false), &json!(true)]);
}
