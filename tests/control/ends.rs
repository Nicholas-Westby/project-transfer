//! Which way a pull or a push goes, as a program reads it: `from` and `to`
//! name both computers in the list and in the answers. "Pull" says it only
//! to one that knows whose pull it is.

use crate::api_support::api;
use crate::pull_support::*;
use crate::remote_support::*;
use project_transfer::core::{Action, FileGrant};
use serde_json::{Value, json};

/// `from`, `from_id`, `to` and `to_id`.
fn ends(v: &Value) -> Vec<&Value> {
    let keys = ["from", "from_id", "to", "to_id"];
    keys.iter().map(|k| &v[k]).collect()
}

#[test]
fn the_list_and_the_answers_name_the_computer_files_come_from_and_the_one_they_go_to() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (id, _) = garden(&pair, dh.path());
    let grant = FileGrant {
        computers: vec![pair.sandbox_id],
        ..Default::default()
    };
    pair.host.act(Action::ConfigureFiles(id, true, grant));
    pair.host.settle();
    let me = pair.sandbox.state().me.name.clone();
    let there = host_name(&pair);
    let (me_id, there_id) = (json!(pair.sandbox_id), json!(pair.host_id));
    let (me, there) = (json!(me), json!(there));
    let comes = vec![&there, &there_id, &me, &me_id];
    let goes = vec![&me, &me_id, &there, &there_id];

    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    let all = list["commands"].as_array().unwrap();
    let entry = |name: &str| all.iter().find(|c| c["name"] == name).unwrap();
    assert_eq!(ends(entry("Pull files")), comes, "{list}");
    assert_eq!(ends(entry("Push files")), goes, "{list}");

    let ran = |name: &str| api.run(json!({ "command": name, "project": "garden" }));
    let (_, pulled) = ran("Pull files");
    assert_eq!(ends(&pulled), comes, "{pulled}");
    let (_, pushed) = ran("Push files");
    assert_eq!(ends(&pushed), goes, "{pushed}");
    let (_, asked) = api.transfer(json!({ "direction": "pull", "project": "garden" }));
    assert_eq!(
        (&asked["direction"], ends(&asked)),
        (&json!("pull"), comes),
        "{asked}"
    );
}

/// Nothing moves, so neither copy is an end of anything.
#[test]
fn a_check_says_which_two_copies_it_looks_at() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let id = project(&pair.host, dh.path(), "garden");
    let grant = |description: &str| FileGrant {
        computers: vec![pair.sandbox_id],
        description: description.into(),
        ..Default::default()
    };
    pair.host.act(Action::ConfigureCompare(id, grant("")));
    pair.host.act(Action::ConfigureStatus(id, grant("")));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    let copies = format!(
        "the copies of `garden` on this computer and {}",
        host_name(&pair)
    );
    let all = list["commands"].as_array().unwrap();
    assert_eq!(all.len(), 2, "{list}");
    for c in all {
        let said = c["description"].as_str().unwrap();
        assert!(said.contains(&copies), "{said}");
        assert!(c.get("from").is_none() && c.get("to").is_none(), "{c}");
    }
    // What the other computer's user wrote of it stays as it is.
    pair.host
        .act(Action::ConfigureCompare(id, grant("Before a release.")));
    pair.host.settle();
    let (_, list) = api.json("/v1/commands");
    let all = list["commands"].as_array().unwrap();
    assert!(
        all.iter().any(|c| c["description"] == "Before a release."),
        "{list}"
    );
}
