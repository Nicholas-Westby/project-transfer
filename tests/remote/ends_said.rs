//! What the activity of both computers says once a run on one of them for
//! the other ends: how it went, and how long the computer that ran it says
//! it took.
#![cfg(unix)]

use crate::chain_support::{chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::core::{Action, AppCore, RunClock};
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::units::run_time;

/// Waits for the activity of `core` to say `line`, with the time by `clock`
/// for each `<time>`.
fn says(core: &AppCore, line: &str, clock: &RunClock) {
    let line = line.replace("<time>", &run_time(clock.read().expect("a time")));
    wait(core, &line, |s| s.activity.iter().any(|l| l.text == line));
}

/// Runs `id` for the sandbox to its end, stopped from there once it prints
/// something if `stop`, and waits for the host and the sandbox to say so.
fn ends(pair: &Pair, project: ProjectId, id: CommandId, stop: bool, said: [&str; 2]) {
    pair.run(project, id, &[]);
    if stop {
        let key = (pair.host_id, project, id);
        wait(&pair.sandbox, "it to print", |s| {
            s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
        });
        pair.sandbox
            .act(Action::StopRemote(pair.host_id, project, id));
    }
    let there = pair.finished(id).clock;
    wait(&pair.host, "the host to end it too", |s| {
        let run = s.command_runs.get(&id);
        run.is_some_and(|r| r.clock.next_second().is_none())
    });
    let here = pair.host.state().command_runs[&id].clock.clone();
    let [host, sandbox] = [&pair.host, &pair.sandbox].map(|core| core.state().me.name.clone());
    let named = |line: &str| line.replace("<host>", &host).replace("<sandbox>", &sandbox);
    says(&pair.host, &named(said[0]), &here);
    says(&pair.sandbox, &named(said[1]), &there);
}

#[test]
fn both_computers_say_how_long_a_command_took() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = pair.offered(garden, "Build", "sleep 0.1; exit 3");
    let ended = [
        "<sandbox> ran `Build` in `garden`: exit code 3 in <time>.",
        "`Build` in `garden` on <host> finished with exit code 3 in <time>.",
    ];
    ends(&pair, garden, build, false, ended);
    let serve = pair.offered(garden, "Serve", "echo up; exec sleep 60");
    let stopped = [
        "`Serve`, which <sandbox> ran in `garden`, was stopped after <time>.",
        "`Serve` in `garden` on <host> was stopped after <time>.",
    ];
    ends(&pair, garden, serve, true, stopped);
}

#[test]
fn both_computers_say_how_long_a_chain_took() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let commands = [
        ("Fetch", "sleep 0.1"),
        ("Check", "exit 3"),
        ("Serve", "echo up; exec sleep 60"),
    ];
    let [fetch, check, serve] =
        commands.map(|(name, line)| command(&pair.host, garden, name, line));
    let passes = pair.offered_chain(garden, "Passes", chain([step(fetch), step(fetch)]));
    let passed = [
        "<sandbox> ran the chain `Passes` in `garden`: it passed in <time>.",
        "`Passes` in `garden` on <host> finished with exit code 0 in <time>.",
    ];
    ends(&pair, garden, passes, false, passed);
    let fails = pair.offered_chain(garden, "Fails", chain([step(fetch), step(check)]));
    let failed = [
        "<sandbox> ran the chain `Fails` in `garden`: it failed after <time>, as a step didn't \
         pass.",
        "`Fails` in `garden` on <host> finished with exit code 3 in <time>.",
    ];
    ends(&pair, garden, fails, false, failed);
    let serves = pair.offered_chain(garden, "Serves", chain([step(serve)]));
    let stopped = [
        "The chain `Serves`, which <sandbox> ran in `garden`, was stopped after <time>.",
        "`Serves` in `garden` on <host> was stopped after <time>.",
    ];
    ends(&pair, garden, serves, true, stopped);
}

/// The host goes while a run is under way there. It ends the run as it goes,
/// and may or may not get to say so.
#[test]
fn a_run_that_is_lost_says_after_how_long() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; exec sleep 60");
    pair.run(garden, serve, &[]);
    let key = (pair.host_id, garden, serve);
    wait(&pair.sandbox, "it to print", |s| {
        s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
    });
    let name = pair.host.state().me.name.clone();
    let Pair { host, sandbox, .. } = pair;
    drop(host);
    wait(&sandbox, "the run to end", |s| {
        s.remote_runs[&key].clock.next_second().is_none()
    });
    let took = sandbox.state().remote_runs[&key].clock.read();
    let took = run_time(took.expect("a time"));
    let ends = ["failed after", "was stopped after"]
        .map(|how| format!("`Serve` in `garden` on {name} {how} {took}"));
    wait(&sandbox, &ends[0], |s| {
        let mut said = s.activity.iter();
        said.any(|l| ends.iter().any(|end| l.text.starts_with(end)))
    });
}
