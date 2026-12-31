use crate::{api_support::api, remote_support::*};
use serde_json::json;

#[test]
fn groups_use_local_order_and_distinguish_remote_commands() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let there = project(&pair.host, dh.path(), "garden");
    let here = project(&pair.sandbox, ds.path(), "garden");
    let remote = pair.offered(there, "Check", "echo private");
    let local = command(&pair.sandbox, here, "Check", "echo local");
    let api = api(&pair.sandbox);
    let path = "/v1/groups";
    assert_eq!(api.get(path, None).0, 401);
    // An edit whose body has no length would be read as no edit at all.
    let unsized_edit = api
        .raw("POST /v1/groups HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n\r\n");
    assert!(unsized_edit.starts_with("HTTP/1.1 411 "), "{unsized_edit}");
    let edit =
        |action, group| api.post(path, json!({"project":here,"action":action,"group":group}));
    assert_eq!(edit("create", "Work").0, 200);
    assert_eq!(edit("create", "work").0, 409);
    assert_eq!(edit("create", "Ungrouped").0, 409);
    assert_eq!(edit("create", "Build").0, 200);
    let move_to = |computer: Option<uuid::Uuid>, group| {
        api.post(path,json!({"project":"garden","action":"move","group":group,"command":"Check","computer":computer}))
    };
    assert_eq!(move_to(None, "Work").0, 200);
    // This computer's own layout: a program hears how far a list goes.
    let far =
        json!({"project":"garden","action":"move","group":"Work","command":"Check","position":9});
    let (code, why) = api.post(path, far);
    assert_eq!(code, 400, "{why}");
    assert!(why.to_string().contains("from 1 to 1"), "{why}");
    assert_eq!(move_to(Some(pair.host_id), "Work").0, 200);
    let (code, result) = move_to(Some(pair.host_id), "Build");
    assert_eq!(code, 200, "{result}");
    assert_eq!(result["groups"][0]["commands"][0]["id"], json!(local));
    assert_eq!(result["groups"][1]["commands"][0]["id"], json!(remote));
    assert!(!result.to_string().contains("echo"));
    assert_eq!(move_to(None, "Missing").0, 404);
    assert_eq!(edit("delete", "Work").0, 200);
    let list = api.json(path).1;
    let p = &list["projects"][0];
    assert_eq!(p["ungrouped"][0]["id"], json!(local));
    assert_eq!(p["groups"][0]["commands"][0]["id"], json!(remote));
    assert_eq!(pair.sandbox.state().me.command_order[&here].groups.len(), 1);
    assert!(pair.host.state().me.command_order.is_empty());
}

#[test]
fn groups_share_the_review_with_new_commands_and_change_only_the_host_layout() {
    use crate::proposal_support::{asked, decide, named, new_one, proposed, waiting};
    use project_transfer::model::groups::Row;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let check = pair.offered(garden, "Check", "echo checking");
    let old = pair.host.state().project(garden).unwrap().commands.clone();
    let api = api(&pair.sandbox);
    let id = proposed(
        &api,
        json!({"items":[
            new_one("garden", "Build"),
            {"project":"garden","name":"Release","chain":[{"run":"Build"}]},
            {"project":"garden","reason":"Keep release tools together","groups":[
                {"action":"create","group":"Test"},
                {"action":"create","group":"Release tools"},
                {"action":"move","group":"Release tools","command":"Release"},
                {"action":"move","group":"Release tools","command":"Build","position":1},
                {"action":"move","group":"Test","command":check},
                {"action":"rename","group":"Test","name":"Checks"},
                {"action":"reorder","group":"Release tools","position":1},
                {"action":"sort","alphabetical":true}
            ]}
        ]}),
    );
    let r = waiting(&pair.host);
    assert_eq!(r.items.len(), 3);
    assert!(pair.host.state().me.command_order.is_empty());
    assert_eq!(pair.host.state().project(garden).unwrap().commands, old);
    let summary = asked(&api, &id);
    assert_eq!(summary["items"][2]["kind"], "groups");
    assert_eq!(summary["items"][2]["state"], "waiting");
    decide(&pair.host, &r, &[0, 1, 2], "");
    let summary = asked(&api, &id);
    assert_eq!(summary["items"][2]["state"], "accepted", "{summary}");
    assert!(summary["items"][2]["command_id"].is_null());
    let order = pair.host.state().me.command_order[&garden].clone();
    let build = named(&pair.host, garden, "Build").unwrap();
    let release = named(&pair.host, garden, "Release").unwrap();
    assert_eq!(order.groups[0].rows, [Row::Here(build), Row::Here(release)]);
    assert_eq!(order.groups[1].name, "Checks");
    assert_eq!(order.groups[1].rows, [Row::Here(check)]);
    assert!(order.alphabetical);
    assert!(pair.sandbox.state().me.command_order.is_empty());
    let r = json!({"items":[{"project":"garden","reason":"Remove unused group","groups":[{"action":"delete","group":"Checks"}]}]});
    let id = proposed(&api, r.clone());
    decide(&pair.host, &waiting(&pair.host), &[], "Keep it");
    assert_eq!(asked(&api, &id)["items"][0]["state"], "rejected");
    assert_eq!(pair.host.state().me.command_order[&garden], order);
    proposed(&api, r);
    decide(&pair.host, &waiting(&pair.host), &[0], "");
    assert_eq!(
        pair.host.state().me.command_order[&garden].loose,
        [Row::Here(check)]
    );
    assert_eq!(
        pair.host.state().project(garden).unwrap().commands[0],
        old[0]
    );
}

#[test]
fn host_rejects_invalid_or_stale_group_edits() {
    use crate::proposal_support::{propose, proposed, send, waiting};
    use project_transfer::core::Action;
    use project_transfer::model::groups::CommandOrder;
    use project_transfer::proposals::{Decision, groups::review};
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let private = command(&pair.host, garden, "Private", "echo private");
    let api = api(&pair.sandbox);
    let req = |edit| json!({"items":[{"project":"garden","reason":"Simplify","groups":[edit]}]});
    for edit in [
        json!({"action":"create","group":"Ungrouped"}),
        json!({"action":"create","group":"T\u{200b}est"}),
        json!({"action":"move","group":"Ungrouped","command":private}),
        json!({"action":"move","group":"Ungrouped","command":"Private","computer":"Here"}),
        json!({"action":"rename","group":"Missing","name":"Test"}),
        json!({"action":"sort","alphabetical":true,"command":"wut"}),
    ] {
        let (code, body) = propose(&api, req(edit));
        assert_eq!(code, 400, "{body}");
        assert!(pair.host.state().proposals.is_empty());
    }
    proposed(&api, req(json!({"action":"create","group":"Build"})));
    let r = waiting(&pair.host);
    let shown = {
        let s = pair.host.state();
        review(&r, 0, &s.projects, &s.me).unwrap().hash
    };
    let other = CommandOrder {
        alphabetical: true,
        ..Default::default()
    };
    pair.host.act(Action::OrderCommands(garden, other.clone()));
    pair.host.settle();
    send(&pair.host, &r, vec![(0, Decision::Accept { shown })], "");
    assert_eq!(pair.host.state().me.command_order[&garden], other);
    assert!(waiting(&pair.host).items[0].problem.is_some());
}

/// A proposal refused for its position would count out the rows of a
/// group, the host's own among them, with nothing shown to the host's user.
#[test]
fn a_position_past_the_end_is_the_end_and_counts_nothing_out() {
    use crate::proposal_support::{decide, propose, proposed, waiting};
    use project_transfer::core::Action;
    use project_transfer::model::groups::{CommandOrder, Group, Row};
    use project_transfer::proposals::groups::review;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let own = [
        command(&pair.host, garden, "Private", "echo private"),
        command(&pair.host, garden, "Other", "echo other"),
    ];
    let check = pair.offered(garden, "Check", "echo checking");
    let build = Group {
        name: "Build".into(),
        rows: own.map(Row::Here).to_vec(),
        ..Group::default()
    };
    let order = CommandOrder {
        groups: vec![build],
        ..Default::default()
    };
    pair.host.act(Action::OrderCommands(garden, order));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let req = |position: usize| {
        json!({"items":[{"project":"garden","reason":"Tidy","groups":[
            {"action":"move","group":"Build","command":check,"position":position},
            {"action":"reorder","group":"Build","position":position}
        ]}]})
    };
    // No list has a position 0, whatever it holds.
    assert_eq!(propose(&api, req(0)).0, 400);
    let places = [
        (1, "at position 1"),
        (3, "at position 3"),
        (99, "at the end"),
    ];
    for (position, place) in places {
        proposed(&api, req(position));
        let r = waiting(&pair.host);
        let lines = {
            let s = pair.host.state();
            review(&r, 0, &s.projects, &s.me).unwrap().lines
        };
        let moved = format!("Move “Check” from “Ungrouped” to “Build” {place}");
        assert_eq!(lines, [moved.as_str(), "Move group “Build” to position 1"]);
        let accept: &[usize] = if position == 99 { &[0] } else { &[] };
        decide(&pair.host, &r, accept, "");
    }
    let rows = pair.host.state().me.command_order[&garden].groups[0]
        .rows
        .clone();
    assert_eq!(rows, [own[0], own[1], check].map(Row::Here));
}

#[test]
fn group_edits_wait_for_the_command_and_never_apply_partly() {
    use crate::proposal_support::{accept_only, decide, new_one, proposed, waiting};
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    proposed(
        &api,
        json!({"items":[
            new_one("garden","Build"),
            {"project":"garden","reason":"Group the new command","groups":[
                {"action":"create","group":"Build tools"},
                {"action":"move","command":"Build","group":"Build tools"}
            ]}
        ]}),
    );
    accept_only(&pair.host, &waiting(&pair.host), 1);
    assert!(waiting(&pair.host).items[1].problem.is_some());
    assert!(pair.host.state().me.command_order.is_empty());
    decide(&pair.host, &waiting(&pair.host), &[1], "");
    assert!(waiting(&pair.host).items[1].problem.is_some());
    assert!(pair.host.state().me.command_order.is_empty());
    assert!(
        pair.host
            .state()
            .project(garden)
            .unwrap()
            .commands
            .is_empty()
    );
}
