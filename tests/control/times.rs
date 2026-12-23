//! How long a run took, as a program hears it: the run's own time, by the
//! computer that ran it.
#![cfg(unix)]

use crate::api_support::{Api, api};
use crate::core_support::wait;
use crate::pull_support::garden;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, FileGrant};
use project_transfer::model::{CommandId, ProjectId};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long the host's user leaves a question. Far longer than the time
/// between a run's end and the program's answer, also on a busy computer.
const LEFT: Duration = Duration::from_millis(1500);

fn ms(answer: &Value) -> u64 {
    let ms = &answer["duration_ms"];
    ms.as_u64().unwrap_or_else(|| panic!("{ms} in {answer}"))
}

/// Runs `command`, which the host's user allows only once it waited a
/// while. Gives the answer, and all the time it took but that while.
fn allowed_late(pair: &Pair, api: &Api, command: &str) -> (Value, u64) {
    std::thread::scope(|s| {
        let began = Instant::now();
        let asking = s.spawn(|| api.run(json!({ "command": command })));
        wait(&pair.host, "the question", |s| !s.approvals.is_empty());
        let shown = Instant::now();
        std::thread::sleep(LEFT);
        let id = pair.host.state().approvals[0].id;
        let left = shown.elapsed();
        pair.host.act(Action::AnswerRun(id, true));
        let (code, answer) = asking.join().unwrap();
        assert_eq!(code, 200, "{answer}");
        let rest = began.elapsed() - left;
        (answer, rest.as_millis() as u64)
    })
}

/// The host's command `id` asks its user before each run.
fn gate(pair: &Pair, project: ProjectId, id: CommandId, text: CommandText) {
    pair.host.act(Action::EditRemote(
        project,
        id,
        text,
        vec![pair.sandbox_id],
        true,
    ));
    pair.host.settle();
}

#[test]
fn a_run_is_timed_from_when_it_was_allowed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, folder) = garden(&pair, dh.path());
    // Enough of them that reading them all takes a while.
    for n in 0..400 {
        std::fs::write(folder.join(format!("{n}.txt")), vec![b'a'; 20_000]).unwrap();
    }
    let build = pair.offered(garden, "Build", "sleep 0.2; echo built");
    let text = CommandText::new("Build", "sleep 0.2; echo built");
    gate(&pair, garden, build, text);
    let asks = || FileGrant {
        computers: vec![pair.sandbox_id],
        gated: true,
        ..Default::default()
    };
    pair.host.act(Action::ConfigureStatus(garden, asks()));
    pair.host.act(Action::ConfigureCompare(garden, asks()));
    pair.host.act(Action::ConfigureFiles(garden, false, asks()));
    pair.host.settle();
    let api = api(&pair.sandbox);
    for command in ["Build", "Transfer status", "Compare project", "Pull files"] {
        let (ran, rest) = allowed_late(&pair, &api, command);
        assert!(ms(&ran) <= rest, "{command}: {rest} ms at most, {ran}");
        assert!(ms(&ran) > 0, "{command}: {ran}");
        if command == "Build" {
            assert!(ms(&ran) >= 200, "{ran}");
        }
    }
}

#[test]
fn a_completion_says_how_long_the_run_took() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Build", "sleep 0.2; echo built");
    let api = api(&pair.sandbox);
    let after = api.post("/v1/events", json!({})).1["cursor"].clone();
    let (_, ran) = api.run(json!({ "command": "Build" }));
    let listen = json!({ "after": after, "timeout_seconds": 10 });
    let (_, heard) = api.post("/v1/events", listen);
    assert!(ms(&ran) >= 200, "{ran}");
    assert_eq!(ms(&heard["events"][0]), ms(&ran), "{heard}");
}
