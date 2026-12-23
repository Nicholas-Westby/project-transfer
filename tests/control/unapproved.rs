//! What a program is told whose time runs out while nobody on the other
//! computer has approved what it asks for. Nothing was compared or copied
//! by then, and more time is not all that can help. And what it is told
//! when someone there says no.

use crate::api_support::api;
use crate::core_support::wait;
use crate::pull_support::garden;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, FileGrant, Outcome};
use project_transfer::model::groups::Row;
use serde_json::{Value, json};

#[test]
fn a_program_is_told_that_nobody_there_approved_it_in_time() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (p, _) = garden(&pair, dh.path());
    let grant = || FileGrant {
        computers: vec![pair.sandbox_id],
        gated: true,
        ..Default::default()
    };
    pair.host.act(Action::ConfigureFiles(p, false, grant()));
    pair.host.act(Action::ConfigureCompare(p, grant()));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let listed = api.json("/v1/commands").1;
    assert_eq!(listed["commands"].as_array().unwrap().len(), 2, "{listed}");
    let host = pair.host.state().me.name.clone();

    // All at once, as each takes the whole second.
    let ask = |path: &'static str, mut body: Value| {
        body["timeout_seconds"] = json!(1);
        let (status, answer) = api.post(path, body);
        assert_eq!(status, 504, "{answer}");
        answer["error"].as_str().unwrap().to_string()
    };
    let (check, compare, pull) = std::thread::scope(|scope| {
        let check = scope.spawn(|| ask("/v1/run", json!({"command": "Compare project"})));
        let compare = scope.spawn(|| ask("/v1/compare", json!({"project": "garden"})));
        let pull = ask("/v1/run", json!({"command": "Pull files"}));
        (check.join().unwrap(), compare.join().unwrap(), pull)
    });
    let again = "Ask again once someone is there, or allow more time with \"timeout_seconds\".";
    assert_eq!(
        check,
        format!(
            "`Compare project` hadn't started on {host}, as far as {host} had said, when your 1 \
             second ran out, so the run was called off. Someone on {host} has to approve each \
             run of it, and may not have by then. {again}"
        )
    );
    assert_eq!(
        compare,
        format!(
            "Comparing `garden` with {host} was still waiting for someone there to approve it \
             when your 1 second ran out, so nothing was compared. {again}"
        )
    );
    assert_eq!(
        pull,
        format!(
            "`Pull files` was still waiting for someone on {host} to approve it when your 1 \
             second ran out, so nothing was pulled. {again}"
        )
    );
    // This computer's own user reads the same.
    let s = pair.sandbox.state();
    let said = s.activity.iter().any(|a| {
        a.text.ends_with(
            "and its 1 second ran out before anyone there approved it. Nothing was pulled.",
        )
    });
    assert!(said, "{:?}", s.activity);
    for c in &pair.host.state().project(p).unwrap().commands {
        let row = Row::There(pair.host_id, c.id);
        let run = s.history.recent(p, row).next().unwrap();
        assert_eq!(run.outcome, Outcome::TimedOut, "{}", c.label);
        assert_eq!(run.clock.read(), None, "{}", c.label);
    }
}

/// A command of its user's own and one the app has built in.
#[test]
fn a_program_is_told_who_denied_its_run() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (p, _) = garden(&pair, dh.path());
    let build = pair.offered(p, "Build", "echo built");
    let text = CommandText::new("Build", "echo built");
    let only = vec![pair.sandbox_id];
    pair.host
        .act(Action::EditRemote(p, build, text, only.clone(), true));
    let grant = FileGrant {
        computers: only,
        gated: true,
        ..Default::default()
    };
    pair.host.act(Action::ConfigureStatus(p, grant));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let host = pair.host.state().me.name.clone();
    let denied = format!("Someone on {host} denied the request.");
    for command in ["Build", "Transfer status"] {
        let (status, answer) = std::thread::scope(|scope| {
            let job = scope.spawn(|| api.run(json!({ "command": command })));
            wait(&pair.host, "the request", |s| !s.approvals.is_empty());
            let ask = pair.host.state().approvals[0].id;
            pair.host.act(Action::AnswerRun(ask, false));
            job.join().unwrap()
        });
        assert_eq!(
            (status, &answer["error"]),
            (502, &json!(denied)),
            "{command}"
        );
    }
    // This computer's own user reads the same.
    let said = format!("A program on this computer asked {host} for `Build`: {denied}");
    let s = pair.sandbox.state();
    let all = &s.activity;
    assert!(all.iter().any(|a| a.text == said), "{all:?}");
}
