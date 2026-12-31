//! Groups in groups, as a program makes them here and proposes them for a
//! paired computer: each goes by its whole path.

use crate::api_support::{Api, api};
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::model::ProjectId;
use project_transfer::model::groups::Row;
use project_transfer::model::outline::full_name;
use serde_json::{Value, json};

/// Every group's whole name, and how many rows it has of its own.
fn names(groups: &Value) -> Vec<(String, usize)> {
    let all = groups.as_array().unwrap().iter();
    all.map(|g| {
        let name = g["name"].as_str().unwrap().to_owned();
        (name, g["commands"].as_array().unwrap().len())
    })
    .collect()
}

fn have(want: &[(&str, usize)]) -> Vec<(String, usize)> {
    want.iter()
        .map(|(n, rows)| (n.to_string(), *rows))
        .collect()
}

fn edit(api: &Api, body: Value) -> Vec<(String, usize)> {
    let (status, answer) = api.post("/v1/groups", body);
    assert_eq!(status, 200, "{answer}");
    names(&answer["groups"])
}

#[test]
fn a_program_makes_moves_and_deletes_groups_in_groups_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let here = project(&pair.sandbox, ds.path(), "garden");
    command(&pair.sandbox, here, "Tag", "echo tagged");
    let api = api(&pair.sandbox);
    let of = |mut body: Value| {
        body["project"] = json!("garden");
        body
    };
    let group = "Build > Release";
    // The one it is in comes with it.
    let after = edit(&api, of(json!({"action": "create", "group": group})));
    assert_eq!(after, have(&[("Build", 0), (group, 0)]));
    let tag = json!({"action": "move", "group": group, "command": "Tag"});
    let after = edit(&api, of(tag));
    assert_eq!(after, have(&[("Build", 0), (group, 1)]));
    edit(&api, of(json!({"action": "create", "group": "Release"})));
    let renamed = json!({"action": "rename", "group": group, "name": "Ship"});
    let after = edit(&api, of(renamed));
    let now = [("Build", 0), ("Build > Ship", 1), ("Release", 0)];
    assert_eq!(after, have(&now));
    // What was in a group that goes moves up, and numbers its name where
    // that is taken.
    let back = json!({"action": "rename", "group": "Build > Ship", "name": "Release"});
    edit(&api, of(back));
    let after = edit(&api, of(json!({"action": "delete", "group": "Build"})));
    assert_eq!(after, have(&[("Release 2", 1), ("Release", 0)]));
}

fn groups(changes: Value) -> Value {
    json!({"items": [{"project": "garden", "reason": "Tidier.", "groups": changes}]})
}

/// The layout the host's user has, by whole names.
fn layout(pair: &Pair, garden: ProjectId) -> Vec<(String, Vec<Row>)> {
    let s = pair.host.state();
    let Some(order) = s.me.command_order.get(&garden) else {
        return Vec::new();
    };
    let row = |i: usize| (full_name(&order.groups, i), order.groups[i].rows.clone());
    (0..order.groups.len()).map(row).collect()
}

#[test]
fn a_proposal_puts_a_command_in_a_group_in_a_group_there() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let check = pair.offered(garden, "Check", "echo checking");
    let api = api(&pair.sandbox);
    let group = "Build > Release";
    proposed(
        &api,
        groups(json!([
            {"action": "create", "group": group},
            {"action": "move", "group": group, "command": "Check"},
        ])),
    );
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let build = ("Build".to_string(), Vec::new());
    let release = (group.to_string(), vec![Row::Here(check)]);
    assert_eq!(layout(&pair, garden), [build.clone(), release]);

    // The next one finds the group by its path, as its user has it by then.
    let made = json!([{"action": "rename", "group": group, "name": "Ship"}]);
    proposed(&api, groups(made));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let ship = ("Build > Ship".to_string(), vec![Row::Here(check)]);
    assert_eq!(layout(&pair, garden), [build, ship]);
}
