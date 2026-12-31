//! Another computer's command groups, for a program here to propose edits
//! of: what that computer tells of its rows and to whom, and a move of one
//! that this computer may not run.

use crate::api_support::{Api, api};
use crate::proposal_support::{decide, named, propose, proposed, runs_for, waiting};
use crate::pull_support::{garden, host_name, pull};
use crate::remote_support::*;
use project_transfer::core::Action;
use project_transfer::model::groups::{CommandOrder, Group, Row};
use project_transfer::model::{CommandId, InstanceId, ProjectId};
use project_transfer::proposals::groups::review;
use serde_json::{Value, json};
use std::path::Path;

struct Both {
    pair: Pair,
    api: Api,
    garden: ProjectId,
    /// Runs for no other computer.
    deploy: CommandId,
    /// The sandbox may run it.
    check: CommandId,
}

/// Garden on both computers, once the sandbox pulled its files. Its
/// commands stay on the host.
fn both(dh: &Path, ds: &Path) -> Both {
    let pair = paired_with_api(dh, ds);
    let (garden, _) = garden(&pair, dh);
    let api = api(&pair.sandbox);
    pull(&api);
    let deploy = command(&pair.host, garden, "Deploy", "./deploy.sh --key hunter2");
    let check = pair.offered(garden, "Check", "echo checking");
    Both {
        pair,
        api,
        garden,
        deploy,
        check,
    }
}

fn listed(api: &Api, computer: &str) -> (u16, Value) {
    api.json(&format!(
        "/v1/groups?computer={}",
        computer.replace(' ', "+")
    ))
}

fn edits(project: &str, groups: Value) -> Value {
    json!({"items": [{"project": project, "reason": "Keep releases together.", "groups": groups}]})
}

#[test]
fn a_program_lists_every_row_the_other_computer_keeps_and_nothing_else_of_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Both {
        pair,
        api,
        garden,
        deploy,
        check,
    } = both(dh.path(), ds.path());
    // One project only the host has, one the sandbox has by the same name
    // that isn't the same, and a row that runs on the sandbox.
    let site = project(&pair.host, dh.path(), "site");
    command(&pair.host, site, "Secret", "echo secret");
    project(&pair.sandbox, ds.path(), "site");
    let release = Group {
        name: "Release".into(),
        rows: vec![
            Row::There(pair.sandbox_id, CommandId::from_u128(9)),
            Row::Here(deploy),
        ],
        ..Group::default()
    };
    let order = CommandOrder {
        groups: vec![release],
        ..Default::default()
    };
    pair.host.act(Action::OrderCommands(garden, order));
    pair.host.settle();
    let host = host_name(&pair);
    let pull_files = named(&pair.host, garden, "Pull files").unwrap();
    let expected = json!({
        "computer": host,
        "computer_id": pair.host_id,
        "projects": [{
            "project": "garden",
            "project_id": garden,
            "groups": [
                {"name": "Release", "commands": [{"id": deploy, "name": "Deploy"}]}
            ],
            "ungrouped": [
                {"id": pull_files, "name": "Pull files"},
                {"id": check, "name": "Check"}
            ],
        }],
    });
    assert_eq!(listed(&api, &host), (200, expected.clone()));
    assert_eq!(listed(&api, &pair.host_id.to_string()), (200, expected));
    // This computer's own list is as it was.
    let own = api.json("/v1/groups").1;
    assert_eq!(own["projects"].as_array().unwrap().len(), 2, "{own}");
    assert!(own["computer"].is_null(), "{own}");
}

#[test]
fn a_program_moves_a_command_it_may_not_run_and_still_may_not_run_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Both {
        pair,
        api,
        garden,
        deploy,
        check,
    } = both(dh.path(), ds.path());
    let pull_files = named(&pair.host, garden, "Pull files").unwrap();
    let before = pair.host.state().project(garden).unwrap().commands.clone();
    proposed(
        &api,
        edits(
            "garden",
            json!([
                {"action": "create", "group": "Release"},
                {"action": "move", "command": deploy, "group": "Release"},
                {"action": "move", "command": "check", "group": "Release", "position": 1},
                {"action": "move", "command": "Pull files", "group": "Release"}
            ]),
        ),
    );
    let r = waiting(&pair.host);
    let lines = {
        let s = pair.host.state();
        review(&r, 0, &s.projects, &s.me).unwrap().lines
    };
    assert_eq!(
        lines[1..],
        [
            "Move “Deploy” from “Ungrouped” to “Release” at the end",
            "Move “Check” from “Ungrouped” to “Release” at position 1",
            "Move “Pull files” from “Ungrouped” to “Release” at the end",
        ]
    );
    decide(&pair.host, &r, &[0], "");
    let order = pair.host.state().me.command_order[&garden].clone();
    assert_eq!(
        order.groups[0].rows,
        [check, deploy, pull_files].map(Row::Here)
    );
    // Only the order changed: who runs what is as it was.
    let after = pair.host.state().project(garden).unwrap().commands.clone();
    assert_eq!(after, before);
    assert_eq!(
        runs_for(&pair.host, garden, deploy),
        Vec::<InstanceId>::new()
    );
    let (_, commands) = api.json("/v1/commands");
    assert!(!commands.to_string().contains("Deploy"), "{commands}");
    let (status, answer) = api.run(json!({"command": deploy}));
    assert_eq!(status, 404, "{answer}");
}

#[test]
fn a_name_two_commands_have_and_one_that_none_has_are_turned_away() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Both { pair, api, .. } = both(dh.path(), ds.path());
    let host = host_name(&pair);
    let to = |command: &str| {
        let group = json!([{"action": "move", "command": command, "group": "Ungrouped"}]);
        let (status, answer) = propose(&api, edits("garden", group));
        assert_eq!(status, 400, "{answer}");
        answer["error"].as_str().unwrap().to_string()
    };
    let said = to("Depoly");
    assert!(
        said.contains(&format!("{host} has no “Depoly” in “garden”")),
        "{said}"
    );
    // In a project only the host has, nothing says what is there.
    let site = project(&pair.host, dh.path(), "site");
    command(&pair.host, site, "Secret", "echo secret");
    let why = |command: &str| {
        let group = json!([{"action": "move", "command": command, "group": "Ungrouped"}]);
        let (status, answer) = propose(&api, edits("site", group));
        assert_eq!(status, 400, "{answer}");
        answer["error"].as_str().unwrap().replace(command, "it")
    };
    assert_eq!(why("Secret"), why("Missing"));
    assert!(pair.host.state().proposals.is_empty());
}

#[test]
fn while_its_user_takes_no_proposals_the_other_computer_tells_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Both { pair, api, .. } = both(dh.path(), ds.path());
    let host = host_name(&pair);
    pair.host.act(Action::SetTakeProposals(false));
    pair.host.settle();
    let (status, answer) = listed(&api, &host);
    assert_eq!(status, 403, "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(why.contains("\"Let paired computers propose commands\" is off"));
    assert!(!answer.to_string().contains("Deploy"), "{answer}");
    pair.host.act(Action::SetTakeProposals(true));
    pair.host.settle();
    assert_eq!(listed(&api, &host).0, 200);
}

/// Each would otherwise read this computer's own list, or change its own
/// layout, for the other computer's.
#[test]
fn a_mistake_after_the_path_is_said_and_never_answered_as_this_computers_own() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    for (path, status) in [
        ("/v1/groups?computer=", 400),
        ("/v1/groups?name=Desktop", 400),
        ("/v1/groups?computer=%zz", 400),
        ("/v1/groups?computer=Nobody+here", 404),
    ] {
        let (got, answer) = api.json(path);
        assert_eq!(got, status, "{path}: {answer}");
        assert!(answer["error"].is_string(), "{path}: {answer}");
    }
    let edit = json!({"project": "garden", "action": "sort", "alphabetical": true});
    let (status, answer) = api.post(&format!("/v1/groups?computer={}", pair.host_id), edit);
    assert_eq!(status, 400, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("/v1/proposals"));
    let path = format!("/v1/groups?computer={}", pair.host_id);
    assert_eq!(api.get(&path, None).0, 401);
}
