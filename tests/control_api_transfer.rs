//! A program pushes a project to a paired computer, or pulls one from it,
//! through the control API, wherever that computer lets this one: the
//! whole transfer, with nobody to look it over.

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::api;
use core_support::{ALL, wait};
use project_transfer::core::Action;
use project_transfer::model::Permissions;
use pull_support::*;
use remote_support::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// Where the answer says the transfer's one folder is.
fn the_folder(answer: &Value, key: &str) -> PathBuf {
    let folders = folders_of(&answer[key]["folders"]);
    assert_eq!(folders.len(), 1, "{answer}");
    folders[0].1.clone()
}

#[test]
fn a_program_pushes_and_pulls_where_the_other_computer_lets_this_one() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let host = host_name(&pair);
    project(&pair.sandbox, ds.path(), "notes");
    let mine = ds.path().join("src").join("notes");
    write(mine.join("plan.txt"), "beds");
    write(mine.join("data/fetched.csv"), "1,2,3");
    let api = api(&pair.sandbox);

    let (status, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!(status, 403, "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(
        why.starts_with(&format!("{host} doesn't let this computer push to it")),
        "{why}"
    );

    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let (status, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(answer["direction"], "push");
    assert_eq!(answer["pushed"]["files"], 2, "{answer}");
    let theirs = the_folder(&answer, "pushed");
    assert_eq!(tree(&theirs), tree(&mine));
    let said = answer["stdout"].as_str().unwrap();
    assert!(said.starts_with("Pushed 2 files ("), "{said}");
    assert!(said.contains(&format!("of `notes` to {host}.")), "{said}");

    // What only the host changed or made goes too, and is named.
    std::thread::sleep(Duration::from_millis(30));
    write(theirs.join("plan.txt"), "beds and a pond");
    write(theirs.join("scratch.txt"), "made there");
    let (status, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&theirs), tree(&mine), "{answer}");
    assert_eq!(answer["pushed"]["only_there"], 2, "{answer}");
    let said = answer["stdout"].as_str().unwrap();
    for line in [
        format!("Removed from {host}, as this computer doesn't have them:\n  notes/scratch.txt\n"),
        format!("Replaced or removed, with no record that this computer ever had {host}'s copy:\n"),
        "  notes/plan.txt: replaced\n".into(),
        "  notes/scratch.txt: removed\n".into(),
    ] {
        assert!(said.contains(&line), "missing {line:?} in:\n{said}");
    }

    // The other way: what the host has now comes here.
    write(theirs.join("data/more.csv"), "4,5,6");
    let computer = pair.host_id.to_string();
    let ask = json!({ "direction": "pull", "project": "notes", "computer": computer });
    let (status, answer) = api.transfer(ask);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(answer["direction"], "pull");
    assert_eq!(answer["pulled"]["files"], 1, "{answer}");
    assert_eq!(read(mine.join("data/more.csv")), "4,5,6");
    assert_eq!(the_folder(&answer, "pulled"), mine);
    let strip = strip(&pair.sandbox);
    let last = &strip.last().unwrap().1;
    assert!(
        last.starts_with(&format!(
            "A program on this computer pulled 1 file of `notes` from {host} in"
        )),
        "{strip:?}"
    );
}

#[test]
fn the_list_says_which_way_each_project_can_go() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, _) = garden(&pair, dh.path());
    project(&pair.sandbox, ds.path(), "notes");
    let push_only = Permissions {
        may_push_to_me: true,
        may_pull_from_me: false,
    };
    pair.host.act(Action::SetAllows(pair.sandbox_id, push_only));
    pair.host.settle();
    let (status, listed) = api(&pair.sandbox).json("/v1/projects");
    assert_eq!(status, 200, "{listed}");
    let desk = &listed["computers"][0];
    assert_eq!(desk["computer"], host_name(&pair).as_str());
    assert_eq!(
        (&desk["lets_push"], &desk["lets_pull"]),
        (&json!(true), &json!(false))
    );
    let projects = desk["projects"].as_array().unwrap();
    let names: Vec<&str> = projects
        .iter()
        .map(|p| p["project"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["garden", "notes"], "{listed}");
    // Garden goes by Pull files alone.
    assert_eq!(projects[0]["project_id"], garden.to_string());
    assert_eq!(
        (
            &projects[0]["pull"],
            &projects[0]["push"],
            &projects[0]["pull_files_only"]
        ),
        (&json!(true), &json!(false), &json!(true))
    );
    let notes = &projects[1];
    assert_eq!(
        (&notes["here"], &notes["there"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        (&notes["push"], &notes["pull"]),
        (&json!(true), &json!(false))
    );
    let mine = ds.path().join("src").join("notes");
    assert_eq!(
        folders_of(&notes["folders"]),
        [("notes".to_string(), mine)],
        "{listed}"
    );
    assert_eq!(listed["unreachable"], json!([]));

    // A pull through Pull files alone, asked for as a transfer.
    let (status, answer) =
        api(&pair.sandbox).transfer(json!({ "direction": "pull", "project": "garden" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(answer["pulled"]["files"], 2, "{answer}");
}

#[test]
fn turned_off_a_program_can_neither_push_nor_pull() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    garden(&pair, dh.path());
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let api = api(&pair.sandbox);
    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    let off = |(status, answer): (u16, Value)| {
        assert_eq!(status, 403, "{answer}");
        let why = answer["error"].as_str().unwrap();
        assert!(
            why.contains("\"Let programs push and pull projects\" is off"),
            "{why}"
        );
    };
    off(api.transfer(json!({ "direction": "pull", "project": "garden" })));
    off(api.run(json!({ "command": "Pull files" })));
    off(api.json("/v1/projects"));
    // The commands are listed, but not Pull files, which can't run now.
    let (status, listed) = api.json("/v1/commands");
    assert_eq!(status, 200, "{listed}");
    let all = listed["commands"].as_array().unwrap();
    assert!(all.iter().all(|c| c["name"] != "Pull files"), "{listed}");
    let s = pair.sandbox.state();
    assert!(
        s.projects.iter().all(|p| p.name != "garden"),
        "nothing came"
    );
    drop(s);

    pair.sandbox.act(Action::SetControlTransfers(true));
    pair.sandbox.settle();
    let (status, answer) = api.transfer(json!({ "direction": "pull", "project": "garden" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
}

#[test]
fn a_program_hears_what_its_transfer_names_wrong() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let host = host_name(&pair);
    let refused = |body: Value, status: u16, said: &str| {
        let (got, answer) = api.transfer(body);
        assert_eq!(got, status, "{answer}");
        let why = answer["error"].as_str().unwrap();
        assert!(why.contains(said), "{why}");
    };
    refused(
        json!({ "direction": "pull", "project": "pond" }),
        404,
        &format!("{host} has no project `pond`."),
    );
    refused(
        json!({ "direction": "push", "project": "pond" }),
        404,
        "There is no project `pond` on this computer.",
    );
    refused(
        json!({ "direction": "pull", "project": "pond", "computer": "Nowhere" }),
        404,
        "isn't paired with a computer named `Nowhere`",
    );
    refused(
        json!({ "direction": "both", "project": "pond" }),
        400,
        "\"push\" or \"pull\"",
    );
    let (status, answer) = api.json("/v1/transfer");
    assert_eq!(
        (status, &answer["error"]),
        (405, &json!("Use POST for /v1/transfer."))
    );
    // Nothing was asked of the host but its status.
    wait(&pair.sandbox, "the sandbox to settle", |s| {
        s.by_program.is_none()
    });
}

/// The labels of the commands `core`'s project `name` has. A command
/// deleted, or one that stays on the computer that made it, is a record
/// with no text, which isn't counted.
fn commands_of(core: &project_transfer::core::AppCore, name: &str) -> Vec<String> {
    let s = core.state();
    let p = s.projects.iter().find(|p| p.name == name);
    let live = p
        .into_iter()
        .flat_map(|p| p.commands.iter().filter(|c| !c.deleted));
    live.map(|c| c.label.clone()).collect()
}

/// A pull only Pull files allows brings files and no commands, also where
/// the other computer lets this one push; one it lets pull brings them.
#[test]
fn a_pull_that_only_pull_files_allows_brings_no_commands() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, _) = garden(&pair, dh.path());
    command(&pair.host, garden, "Build", "echo built");
    let api = api(&pair.sandbox);
    let pull = |api: &api_support::Api| {
        let (status, answer) = api.transfer(json!({ "direction": "pull", "project": "garden" }));
        assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    };
    pull(&api);
    assert!(commands_of(&pair.sandbox, "garden").is_empty());

    let push_only = Permissions {
        may_push_to_me: true,
        may_pull_from_me: false,
    };
    pair.host.act(Action::SetAllows(pair.sandbox_id, push_only));
    pair.host.settle();
    write(dh.path().join("src/garden/more.txt"), "more");
    pull(&api);
    assert!(commands_of(&pair.sandbox, "garden").is_empty());

    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    write(dh.path().join("src/garden/more2.txt"), "more");
    pull(&api);
    assert_eq!(commands_of(&pair.sandbox, "garden"), ["Build"]);
}
