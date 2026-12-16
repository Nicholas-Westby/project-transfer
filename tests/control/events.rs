#![cfg(unix)]
use crate::{api_support::api, remote_support::*};
use project_transfer::core::Action;
use serde_json::json;

#[test]
fn listen_for_host_runs_replay_by_cursor_and_check_live_grants() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let id = pair.offered(garden, "Publish", "echo secret");
    let api = api(&pair.sandbox);
    let path = "/v1/events";
    let (code, start) = api.post(path, json!({}));
    assert_eq!(code, 200, "{start}");
    assert_eq!(start["events"], json!([]));
    let after = &start["cursor"];
    let cmd = pair.host.state().project(garden).unwrap().commands[0].clone();
    let hash = project_transfer::commands::command_hash(&cmd);
    pair.host
        .act(Action::RunCommand(garden, id, Some(hash), vec![], vec![]));
    let (code, got) = api.post(path, json!({"after":after, "timeout_seconds":5}));
    assert_eq!(code, 200, "{got}");
    assert_eq!(got["events"][0]["command_id"], json!(id));
    assert_eq!(got["events"][0]["exit_code"], 0);
    assert!(!got.to_string().contains("secret"));
    assert_ne!(got["cursor"], *after);
    let read = |cursor: &serde_json::Value| {
        api.post(path, json!({"after":cursor,"timeout_seconds":0}))
            .1
    };
    assert_eq!(read(after), got);
    assert_eq!(read(&got["cursor"])["events"], json!([]));
    assert_eq!(read(&json!(uuid::Uuid::new_v4()))["missed"], true);
    assert_eq!(api.run(json!({"command":id})).0, 200);
    assert_eq!(
        api.post(path, json!({"after":got["cursor"],"timeout_seconds":5}))
            .1["events"][0]["exit_code"],
        0
    );
    pair.host.act(Action::AllowRemoteRuns(garden, id, vec![]));
    pair.host.settle();
    assert_eq!(read(after)["events"], json!([]));
}
