//! Taking a command back from a computer: unticking it, unpairing it or
//! deleting the command also ends a run it has under way, which could
//! otherwise print for it for as long as it likes.
#![cfg(unix)]

use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::core::{Action, RunStatus};
use project_transfer::model::{CommandId, ProjectId};

/// The sandbox runs `Serve`, which doesn't end by itself, and has read
/// its first line.
fn serving(pair: &Pair, dir: &std::path::Path) -> (ProjectId, CommandId) {
    let garden = project(&pair.host, dir, "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300; touch survived");
    pair.run(garden, serve, &[]);
    let key = (pair.host_id, garden, serve);
    wait(&pair.sandbox, "the first line", |s| {
        s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
    });
    (garden, serve)
}

fn stopped_on_the_host(pair: &Pair, dir: &std::path::Path, serve: CommandId) {
    wait(&pair.host, "the command to end on the host", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| r.status == RunStatus::Exited(None))
    });
    assert!(!dir.join("src/garden/survived").exists());
}

#[test]
fn unticking_a_computer_stops_the_run_it_has_under_way() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, serve) = serving(&pair, dh.path());
    pair.host
        .act(Action::AllowRemoteRuns(garden, serve, vec![]));
    stopped_on_the_host(&pair, dh.path(), serve);
    assert_eq!(pair.finished(serve).status, RunStatus::Exited(None));
}

#[test]
fn a_run_goes_on_while_its_computer_stays_ticked() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let brief = pair.offered(garden, "Brief", "echo up; sleep 2; echo done");
    pair.run(garden, brief, &[]);
    let key = (pair.host_id, garden, brief);
    wait(&pair.sandbox, "the first line", |s| {
        s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
    });
    // Saved again with the same computer ticked, and another command gone.
    let other = command(&pair.host, garden, "Other", "true");
    let same = vec![pair.sandbox_id];
    pair.host.act(Action::AllowRemoteRuns(garden, brief, same));
    pair.host.act(Action::DeleteCommand(garden, other));
    let run = pair.finished(brief);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    assert_eq!(printed(&run), [(false, "up"), (false, "done")]);
}

#[test]
fn unpairing_a_computer_stops_the_run_it_has_under_way() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (_, serve) = serving(&pair, dh.path());
    pair.host.act(Action::Unpair(pair.sandbox_id));
    stopped_on_the_host(&pair, dh.path(), serve);
}

/// The other way round: the computer that asked unpairs the one that runs
/// the command. Its rows for that computer go, and with them every way to
/// stop the run, so the run must not go on.
#[test]
fn unpairing_the_computer_that_runs_a_command_stops_the_run_asked_of_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, serve) = serving(&pair, dh.path());
    pair.sandbox.act(Action::Unpair(pair.host_id));
    stopped_on_the_host(&pair, dh.path(), serve);
    wait(&pair.sandbox, "the sandbox to drop the run", |s| {
        !s.remote_runs.contains_key(&(pair.host_id, garden, serve))
    });
    let host = pair.host.state().me.name.clone();
    wait(&pair.sandbox, "the sandbox to say why it ended", |s| {
        let why = format!("{host} is no longer paired with this computer, which stopped the run.");
        s.activity.iter().any(|l| l.text.contains(&why))
    });
}

#[test]
fn deleting_a_command_stops_the_run_another_computer_has_under_way() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, serve) = serving(&pair, dh.path());
    pair.host.act(Action::DeleteCommand(garden, serve));
    stopped_on_the_host(&pair, dh.path(), serve);
}

/// Unpairing forgets what the computer may run before it forgets the
/// computer. The other way round, a write that failed in between would
/// leave it ticked for the day it is paired again.
#[test]
fn an_unpair_that_cannot_untick_the_computer_leaves_it_paired() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Token", "echo token");
    // Something is in the way of the file the projects are saved to.
    let file = dh.path().join("home/projects.json");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir_all(file.join("in the way")).unwrap();
    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    let s = pair.host.state();
    assert!(
        s.peer(pair.sandbox_id).is_some(),
        "it is gone, still ticked"
    );
    let last = s.activity.last().unwrap();
    assert_eq!(last.kind, project_transfer::core::ActivityKind::Error);
}
