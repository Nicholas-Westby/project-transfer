//! Where a chain that another computer runs here goes no further: it
//! changed, someone stopped it or took it back, or a command in it runs
//! already.

use crate::chain_support::{chain, here, on, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::chain::When;
use project_transfer::command_text::CommandText;
use project_transfer::commands::command_hash;
use project_transfer::core::{Action, CommandRun, RunStatus};
use std::path::Path;

/// What the steps noted in the project's folder on the host.
fn trace(dh: &Path) -> String {
    let trace = std::fs::read_to_string(dh.join("src/garden/trace"));
    trace.unwrap_or_default().replace("\r\n", "\n")
}

fn says(run: &CommandRun, line: &str) -> bool {
    run.lines.iter().any(|l| l.text == line)
}

/// What its asker looked over is what runs: a chain that changed since is
/// theirs to look over again, whatever in it did.
#[test]
fn a_chain_that_changed_since_its_asker_saw_it_does_not_run() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = command(&pair.host, garden, "Build", "echo built");
    let release = pair.offered_chain(garden, "Release", chain([step(build)]));
    let seen = pair.stamp(release).unwrap();

    let text = CommandText::new("Build", "echo other");
    pair.host.act(Action::EditCommand(garden, build, text));
    pair.host.settle();
    // As a computer that hasn't heard of it yet asks.
    pair.sandbox.act(Action::RunRemote {
        peer: pair.host_id,
        run: project_transfer::protocol::RunOf {
            project: garden,
            command: release,
            chain: Some(seen.clone()),
            inputs: vec![],
        },
        files: vec![],
    });
    pair.sandbox.settle();
    let run = pair.finished(release);
    let RunStatus::Failed(why) = &run.status else {
        panic!("it ran: {run:?}");
    };
    let host = pair.host.state().me.name.clone();
    assert_eq!(
        why,
        &format!(
            "`Release` changed on {host}, so it did not run. Look it over as it is now, then \
             run it again."
        )
    );
    assert!(!pair.host.state().command_runs.contains_key(&release));

    // Once the sandbox hears of it, it runs as it is.
    wait(&pair.sandbox, "the sandbox to hear of the edit", |s| {
        let known = &s.remote_commands[&pair.host_id];
        let outline = known.iter().find(|c| c.id == release);
        outline.is_some_and(|c| c.chain.as_ref().is_some_and(|o| o.stamp != seen))
    });
    pair.run(garden, release, &[]);
    let run = pair.finished(release);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    assert!(says(&run, "other"), "{run:?}");
}

#[test]
fn stopping_a_chain_from_the_asking_computer_ends_it_there() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = command(&pair.host, garden, "Serve", "echo up; sleep 300");
    let after = command(&pair.host, garden, "After", "echo after");
    let steps = chain([step(serve), on(When::Always, step(after))]);
    let both = pair.offered_chain(garden, "Both", steps);
    pair.run(garden, both, &[]);
    let key = (pair.host_id, garden, both);
    wait(&pair.sandbox, "the first step", |s| {
        let run = s.remote_runs.get(&key);
        run.is_some_and(|r| says(r, "up"))
    });
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, garden, both));
    assert_eq!(pair.finished(both).status, RunStatus::Exited(None));
    wait(&pair.host, "the chain to end on the host", |s| {
        s.command_runs
            .get(&both)
            .is_some_and(|r| r.status == RunStatus::Exited(None))
    });
    assert!(!says(&pair.host.state().command_runs[&both], "after"));
}

/// Taken back while it runs, it goes no further, as a command doesn't.
#[test]
fn a_chain_taken_back_while_it_runs_is_stopped() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = command(&pair.host, garden, "Serve", "echo up; sleep 300");
    let steps = chain([step(serve)]);
    let both = pair.offered_chain(garden, "Both", steps.clone());
    pair.run(garden, both, &[]);
    wait(&pair.host, "the step to run", |s| {
        let run = s.command_runs.get(&both);
        run.is_some_and(|r| says(r, "up"))
    });
    let p = pair.host.state().project(garden).unwrap().clone();
    let mut edit = crate::chain_support::new_chain(&p, "Both", steps, &[]);
    edit.id = Some(both);
    pair.host.act(Action::SaveChain(edit.into()));
    wait(&pair.host, "the chain to end on the host", |s| {
        s.command_runs[&both].status != RunStatus::Running
    });
    let run = pair.finished(both);
    assert_ne!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
}

/// One run of a command at a time, whoever asked: a step waits for one
/// that is under way, as the command asked for by itself does.
#[test]
fn a_step_waits_its_turn_for_a_command_that_runs_already() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let line = here(
        "echo start >> trace; while [ ! -f go ]; do sleep 0.1; done; echo end >> trace",
        "Add-Content trace start; while (!(Test-Path go)) { Start-Sleep -Milliseconds 100 }; \
         Add-Content trace end",
    );
    let build = command(&pair.host, garden, "Build", line);
    let release = pair.offered_chain(garden, "Release", chain([step(build)]));
    let hash = {
        let s = pair.host.state();
        let p = s.project(garden).unwrap();
        command_hash(p.commands.iter().find(|c| c.id == build).unwrap())
    };
    pair.host.act(Action::RunCommand(
        garden,
        build,
        Some(hash),
        vec![],
        vec![],
    ));
    wait(&pair.host, "the host's own run", |s| {
        s.command_runs.contains_key(&build) && !trace(dh.path()).is_empty()
    });
    pair.run(garden, release, &[]);
    let key = (pair.host_id, garden, release);
    wait(&pair.sandbox, "the step to wait", |s| {
        let run = s.remote_runs.get(&key);
        let waits = "Waiting for another run of Build to end.";
        run.is_some_and(|r| says(r, waits))
    });
    assert_eq!(trace(dh.path()), "start\n");
    std::fs::write(dh.path().join("src/garden/go"), "").unwrap();
    assert_eq!(pair.finished(release).status, RunStatus::Exited(Some(0)));
    assert_eq!(trace(dh.path()), "start\nend\nstart\nend\n");
}
