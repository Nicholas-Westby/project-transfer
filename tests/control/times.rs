//! How long a run took, as a program hears it: the run's own time, by the
//! computer that ran it, and that of each step of a chain.
#![cfg(unix)]

use crate::api_support::{Api, api};
use crate::chain_support::{again, chain, group, on, step};
use crate::core_support::wait;
use crate::pull_support::garden;
use crate::remote_support::*;
use project_transfer::chain::{Until, When};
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
fn a_chain_lists_each_time_a_step_ran_and_how_long_that_took() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let keep = |label, line| command(&pair.host, garden, label, line);
    let build = keep("Build", "sleep 0.2; echo built");
    // Up from the third look on.
    let look = keep("Is it up", "echo . >>looks; test $(wc -l <looks) -ge 3");
    let tell = keep("Tell", "echo told");
    let steps = chain([
        step(build),
        group("Wait", [again(Until::Passes, 5, 1, step(look))]),
        again(Until::Count, 2, 0, group("Twice", [step(tell)])),
        on(When::Failure, step(build)),
    ]);
    pair.offered_chain(garden, "Release", steps);
    let api = api(&pair.sandbox);
    let (code, ran) = api.run(json!({ "command": "Release" }));
    assert_eq!(code, 200, "{ran}");
    let steps = ran["steps"].as_array().expect("steps");
    let went: Vec<_> = steps
        .iter()
        .map(|s| json!([s["step"], s["run"], s["try"], s["exit_code"]]))
        .collect();
    assert_eq!(
        went,
        [
            json!(["1", "Build", 1, 0]),
            json!(["2.1", "Is it up", 1, 1]),
            json!(["2.1", "Is it up", 2, 1]),
            json!(["2.1", "Is it up", 3, 0]),
            json!(["3.1", "Tell", 1, 0]),
            json!(["3.1", "Tell", 2, 0]),
        ],
        "{ran}"
    );
    assert!(ms(&steps[0]) >= 200, "{ran}");
    // The waits between the looks are the chain's time, and no step's.
    let all: u64 = steps.iter().map(ms).sum();
    assert!(ms(&ran) >= all + 2000, "{ran}");
}

/// Only what ran has a time.
#[test]
fn a_step_that_could_not_start_is_listed_without_one() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // The folder its commands run in is gone from then on.
    let folder = dh.path().join("src/garden").display().to_string();
    let shift = format!("mv '{folder}' '{folder}-elsewhere'");
    let shift = command(&pair.host, garden, "Move it", &shift);
    let tell = command(&pair.host, garden, "Tell", "echo told");
    pair.offered_chain(garden, "Release", chain([step(shift), step(tell)]));
    let (_, ran) = api(&pair.sandbox).run(json!({ "command": "Release" }));
    assert_eq!(ran["steps"][0]["exit_code"], 0, "{ran}");
    assert!(ms(&ran["steps"][0]) <= ms(&ran), "{ran}");
    let tell = json!({
        "step": "2", "run": "Tell", "try": 1, "exit_code": null, "duration_ms": null,
    });
    assert_eq!(ran["steps"][1], tell, "{ran}");
}

#[test]
fn a_run_that_is_out_of_time_says_how_far_it_got() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = command(&pair.host, garden, "Build", "echo built");
    let serve = command(&pair.host, garden, "Serve", "echo up; exec sleep 60");
    pair.offered_chain(garden, "Release", chain([step(build), step(serve)]));
    let api = api(&pair.sandbox);
    let ask = json!({ "command": "Release", "timeout_seconds": 5 });
    let (code, ran) = api.run(ask);
    assert_eq!((code, &ran["timed_out"]), (200, &json!(true)), "{ran}");
    // The step that was stopped isn't among them.
    let steps = ran["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 1, "{ran}");
    assert_eq!(steps[0]["run"], "Build");
    assert!(ms(&ran) > ms(&steps[0]), "{ran}");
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
