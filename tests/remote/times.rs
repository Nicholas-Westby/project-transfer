//! How long a run on another computer takes: that computer's word for it,
//! on both, and without what the run waited for there.
#![cfg(unix)]

use crate::chain_support::{chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore, FileGrant, RunClock, RunStatus};
use project_transfer::model::groups::Row;
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::units::millis;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long the host keeps a run waiting. Far longer than word of its end
/// takes to get here, also on a busy computer.
const LEFT: Duration = Duration::from_millis(1500);

fn ms(clock: &RunClock) -> u64 {
    millis(clock.read().expect("a time"))
}

/// The time a run ended with, which is no longer counting.
fn ended(clock: &RunClock) -> Option<u64> {
    assert_eq!(clock.next_second(), None, "it still counts");
    clock.read().map(millis)
}

/// The same of the last run of a row, in the history of `core`.
fn past(core: &AppCore, project: ProjectId, row: Row) -> Option<u64> {
    let s = core.state();
    ended(&s.history.recent(project, row).next()?.clock)
}

/// What the run of `id` took by the host and by the sandbox, each as its
/// output panel and its history have it.
fn everywhere(pair: &Pair, project: ProjectId, id: CommandId) -> [Option<u64>; 4] {
    wait(&pair.host, "the host to end the run too", |s| {
        s.command_runs
            .get(&id)
            .is_some_and(|r| r.status != RunStatus::Running)
    });
    let here = pair.host.state().command_runs[&id].clock.clone();
    let there = pair.finished(id).clock;
    [
        ended(&here),
        past(&pair.host, project, Row::Here(id)),
        ended(&there),
        past(&pair.sandbox, project, Row::There(pair.host_id, id)),
    ]
}

/// The host's command `id` asks its user before each run.
fn gate(pair: &Pair, p: ProjectId, id: CommandId, text: CommandText) {
    let computers = vec![pair.sandbox_id];
    pair.host
        .act(Action::EditRemote(p, id, text, computers, true));
    pair.host.settle();
}

/// Lets the run that waits for the host's user go on, after a while.
/// Gives how long it waited at the least.
fn allow_late(pair: &Pair) -> Duration {
    wait(&pair.host, "the question", |s| !s.approvals.is_empty());
    let shown = Instant::now();
    std::thread::sleep(LEFT);
    let id = pair.host.state().approvals[0].id;
    let left = shown.elapsed();
    pair.host.act(Action::AnswerRun(id, true));
    left
}

#[test]
fn both_computers_tell_the_time_of_the_one_that_ran_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = pair.offered(garden, "Build", "sleep 0.3; exit 3");
    let tell = pair.offered_chain(garden, "Release", chain([step(build), step(build)]));
    for id in [build, tell] {
        let began = Instant::now();
        pair.run(garden, id, &[]);
        assert_eq!(pair.finished(id).status, RunStatus::Exited(Some(3)));
        let at_most = millis(began.elapsed());
        let all = everywhere(&pair, garden, id);
        let time = all[0].expect("a time");
        assert!((300..=at_most).contains(&time), "{time} of {at_most}");
        assert_eq!(all, [Some(time); 4]);
    }
}

/// A run waits while an earlier one of the same command is under way.
#[test]
fn the_wait_for_an_earlier_run_is_not_counted() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let line = "until [ -e go ]; do sleep 0.05; done";
    let build = pair.offered(garden, "Build", line);
    let c = pair.host.state().project(garden).unwrap().commands[0].clone();
    let hash = Some(project_transfer::commands::command_hash(&c));
    pair.host
        .act(Action::RunCommand(garden, build, hash, vec![], vec![]));
    wait(&pair.host, "the host's own run", |s| {
        s.command_runs.contains_key(&build)
    });
    pair.run(garden, build, &[]);
    let key = (pair.host_id, garden, build);
    wait(&pair.sandbox, "the host to have the request", |s| {
        s.remote_runs.get(&key).is_some_and(|r| r.waiting)
    });
    std::thread::sleep(LEFT);
    assert_eq!(pair.sandbox.state().remote_runs[&key].clock.read(), None);
    let let_go = Instant::now();
    std::fs::write(dh.path().join("src/garden/go"), "").unwrap();
    let ran = pair.finished(build);
    assert_eq!(ran.status, RunStatus::Exited(Some(0)));
    assert!(ms(&ran.clock) <= millis(let_go.elapsed()));
}

/// Nor is the time the host's user takes to answer, wherever the run is
/// when it asks: a chain stands still meanwhile, on both computers.
#[test]
fn the_wait_for_approval_is_not_counted() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = pair.offered(garden, "Build", "echo built");
    gate(
        &pair,
        garden,
        build,
        CommandText::new("Build", "echo built"),
    );
    let look = command(&pair.host, garden, "Look", "echo fine");
    let release = pair.offered_chain(garden, "Release", chain([step(look), step(build)]));
    for id in [build, release] {
        let began = Instant::now();
        pair.run(garden, id, &[]);
        let left = allow_late(&pair);
        assert_eq!(pair.finished(id).status, RunStatus::Exited(Some(0)));
        let rest = millis(began.elapsed() - left);
        for time in everywhere(&pair, garden, id) {
            let time = time.expect("a time");
            assert!(time <= rest, "{time} of {rest}");
        }
    }
}

#[test]
fn a_chain_that_waits_for_approval_says_so_and_stands_still() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = pair.offered(garden, "Build", "sleep 0.3; echo built");
    let text = CommandText::new("Build", "sleep 0.3; echo built");
    gate(&pair, garden, build, text);
    let release = pair.offered_chain(garden, "Release", chain([step(build)]));
    pair.run(garden, release, &[]);
    let key = (pair.host_id, garden, release);
    let asking = Some("Waiting for approval to run 1 Build");
    wait(&pair.sandbox, "the chain to wait", |s| {
        let run = s.remote_runs.get(&key);
        run.is_some_and(|r| r.at.as_deref() == asking)
    });
    let here = pair.host.state().command_runs[&release].clone();
    let there = pair.sandbox.state().remote_runs[&key].clone();
    assert_eq!(here.at.as_deref(), asking);
    for clock in [&here.clock, &there.clock] {
        assert!(clock.read().is_some() && clock.next_second().is_none());
    }
    wait(&pair.host, "the question", |s| !s.approvals.is_empty());
    let id = pair.host.state().approvals[0].id;
    pair.host.act(Action::AnswerRun(id, true));
    // Then it says what it runs again, and counts.
    wait(&pair.sandbox, "the step to run", |s| {
        let run = s.remote_runs.get(&key);
        run.is_some_and(|r| r.at.as_deref() == Some("Running 1 Build"))
    });
    assert_eq!(pair.finished(release).status, RunStatus::Exited(Some(0)));
}

/// This computer hangs up, so what it counted itself is all it has.
#[test]
fn a_run_stopped_from_here_has_a_time_on_both() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; exec sleep 60");
    pair.run(garden, serve, &[]);
    let key = (pair.host_id, garden, serve);
    wait(&pair.sandbox, "the command to print", |s| {
        s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
    });
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, garden, serve));
    assert_eq!(pair.finished(serve).status, RunStatus::Exited(None));
    for time in everywhere(&pair, garden, serve) {
        assert!(time.is_some_and(|t| t < 50_000), "{time:?}");
    }
}

/// The checks read both computers' folders, once the host's user let them.
#[test]
fn a_check_is_timed_from_when_it_was_allowed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let asks = || FileGrant {
        computers: vec![pair.sandbox_id],
        gated: true,
        ..Default::default()
    };
    pair.host.act(Action::ConfigureStatus(garden, asks()));
    pair.host.act(Action::ConfigureCompare(garden, asks()));
    pair.host.settle();
    pair.sandbox.act(Action::SelectPeer(pair.host_id));
    let host = pair.host_id;
    wait(&pair.sandbox, "the sandbox to hear of both", |s| {
        s.remote_commands
            .get(&host)
            .is_some_and(|all| all.len() == 2)
    });
    let checks = pair.host.state().project(garden).unwrap().commands.clone();
    for c in checks {
        let began = Instant::now();
        pair.run(garden, c.id, &[]);
        let left = allow_late(&pair);
        let ran = pair.finished(c.id);
        assert_eq!(ran.status, RunStatus::Exited(Some(0)), "{}", c.label);
        let rest = millis(began.elapsed() - left);
        let there = Row::There(pair.host_id, c.id);
        assert!(ms(&ran.clock) <= rest, "{}: {ran:?}", c.label);
        assert_eq!(past(&pair.sandbox, garden, there), Some(ms(&ran.clock)));
        // The host's own part in it was to read its folders.
        wait(&pair.host, "the host to note the check", |s| {
            s.history.recent(garden, Row::Here(c.id)).next().is_some()
        });
        let read = past(&pair.host, garden, Row::Here(c.id));
        assert!(read.is_some_and(|t| t <= rest), "{read:?} of {rest}");
    }
}

/// What the host notes of a program's pull and push there, each from the
/// first file to the last.
#[test]
fn a_transfer_another_computer_asked_for_is_timed_here_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let folder: &Path = &dh.path().join("src/garden");
    std::fs::write(folder.join("plan.txt"), "beds").unwrap();
    let grant = || FileGrant {
        computers: vec![pair.sandbox_id],
        ..Default::default()
    };
    pair.host
        .act(Action::ConfigureFiles(garden, false, grant()));
    pair.host.act(Action::ConfigureFiles(garden, true, grant()));
    pair.host.settle();
    let api = crate::api_support::api(&pair.sandbox);
    for name in ["Pull files", "Push files"] {
        if name == "Push files" {
            let folders = pair.sandbox.state().projects[0].folders.clone();
            let here = folders[0].local_path.clone().unwrap();
            std::fs::write(here.join("more.txt"), "seeds").unwrap();
        }
        let began = Instant::now();
        let (code, ran) = api.run(serde_json::json!({ "command": name }));
        assert_eq!(code, 200, "{ran}");
        let all = millis(began.elapsed());
        let commands = pair.host.state().project(garden).unwrap().commands.clone();
        let id = commands.iter().find(|c| c.label == name).unwrap().id;
        wait(&pair.host, "the host to note it", |s| {
            s.history.recent(garden, Row::Here(id)).next().is_some()
        });
        let noted = past(&pair.host, garden, Row::Here(id));
        assert!(
            noted.is_some_and(|t| t <= all),
            "{name}: {noted:?} of {all}"
        );
        let there = Row::There(pair.host_id, id);
        assert_eq!(
            past(&pair.sandbox, garden, there),
            ran["duration_ms"].as_u64()
        );
    }

    // One that only removes reads no file there: no time, which isn't the
    // same as 0 ms.
    std::fs::remove_file(folder.join("plan.txt")).unwrap();
    let (code, ran) = api.run(serde_json::json!({ "command": "Pull files" }));
    assert_eq!(code, 200, "{ran}");
    let commands = pair.host.state().project(garden).unwrap().commands.clone();
    let pull = commands.iter().find(|c| c.label == "Pull files").unwrap();
    wait(&pair.host, "the host to note it too", |s| {
        s.history.recent(garden, Row::Here(pull.id)).count() == 2
    });
    assert_eq!(past(&pair.host, garden, Row::Here(pull.id)), None);
}
