//! A paired computer without general transfer rights can mirror only
//! into the project the other user chose.
mod api_support;
mod chain_support;
mod core_support;
mod remote_support;

use api_support::api;
use project_transfer::core::Action;
use remote_support::{command, paired_with_api, project};
use serde_json::json;
use std::fs;

#[test]
fn scoped_push_replaces_files_without_exchanging_commands_or_giving_a_pull() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let dest = project(&pair.host, dh.path(), "garden");
    let src = project(&pair.sandbox, ds.path(), "garden");
    project(&pair.sandbox, ds.path(), "notes");
    let local = ds.path().join("src/garden");
    let remote = dh.path().join("src/garden");
    fs::write(local.join("plan"), "today").unwrap();
    fs::write(remote.join("plan"), "old").unwrap();
    fs::write(remote.join("removed"), "gone").unwrap();
    command(&pair.sandbox, src, "Private", "echo kept");
    command(&pair.host, dest, "Host", "echo here");
    pair.host
        .act(Action::LetPushFiles(dest, vec![pair.sandbox_id]));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let (status, listed) = api.json("/v1/commands");
    assert_eq!(status, 200);
    assert_eq!(listed["commands"][0]["builtin"], "push_files", "{listed}");
    let (status, answer) = api.run(json!({"command":"Push files","project":"garden"}));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(answer["builtin"], "push_files", "{answer}");
    assert_eq!(fs::read_to_string(remote.join("plan")).unwrap(), "today");
    assert!(!remote.join("removed").exists());
    assert_eq!(
        pair.sandbox.state().project(dest).unwrap().commands.len(),
        1
    );
    assert_eq!(pair.host.state().project(dest).unwrap().commands.len(), 2);
    for (direction, name) in [("pull", "garden"), ("push", "notes")] {
        let (status, answer) = api.transfer(json!({"direction":direction, "project":name}));
        assert_eq!(status, 403, "{answer}");
    }
    fs::write(local.join("again"), "yes").unwrap();
    let ask = json!({"direction":"push","project":"garden"});
    let (status, answer) = api.transfer(ask.clone());
    assert_eq!(status, 200, "{answer}");
    assert!(remote.join("again").exists());
    pair.host.act(Action::LetPushFiles(dest, vec![]));
    pair.host.settle();
    assert_eq!(api.transfer(ask).0, 403);
}
