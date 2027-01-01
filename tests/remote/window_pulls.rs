//! Pulls asked for in the window that go by Pull files: what the window
//! says of one, and that the history lists it, whether it goes through or
//! not. One that a program asks for is listed the same way.

use crate::approval::{last_said, pending};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::core::{
    Action, ActivityKind, AppCore, BatchStep, FileGrant, ItemState, Outcome, TransferState,
};
use project_transfer::model::groups::Row;
use project_transfer::model::{Direction, ProjectId, TransferKind};
use project_transfer::transfer::{BatchRequest, TransferRequest};
use std::path::Path;

/// A project of the host whose files the sandbox may pull, asking each
/// time if `gated`, and the row of Pull files for it on the sandbox.
fn offered(pair: &Pair, dir: &Path, name: &str, gated: bool) -> (ProjectId, Row) {
    let p = project(&pair.host, dir, name);
    let grant = FileGrant {
        computers: vec![pair.sandbox_id],
        gated,
        ..Default::default()
    };
    pair.host.act(Action::ConfigureFiles(p, false, grant));
    pair.host.settle();
    let pull = pair.host.state().project(p).unwrap().commands[0].id;
    pair.sandbox.act(Action::SelectPeer(pair.host_id));
    wait(&pair.sandbox, "word of Pull files", |s| {
        let known = s.remote_commands.get(&pair.host_id);
        known.is_some_and(|all| all.iter().any(|c| c.id == pull))
    });
    (p, Row::There(pair.host_id, pull))
}

/// How the only run of a row ended, whether it has a time, and what is
/// kept of what it said.
fn listed(core: &AppCore, project: ProjectId, row: Row) -> (Outcome, bool, Vec<String>) {
    let s = core.state();
    let runs: Vec<_> = s.history.recent(project, row).collect();
    let [run] = runs[..] else {
        panic!("{} runs", runs.len());
    };
    let said = run.output.lines().map(|l| l.text.clone()).collect();
    (run.outcome, run.clock.read().is_some(), said)
}

/// Its user closed it before anyone there had answered. A look that went on
/// without them would keep asking, and end the next push of the same project
/// as it comes to read a folder there.
#[test]
fn a_pull_that_is_closed_while_it_waits_asks_nobody_any_more() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (shed, _) = offered(&pair, dh.path(), "shed", true);
    let one = Action::Prepare(TransferRequest {
        peer: pair.host_id,
        project: shed,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    });
    let several = Action::PrepareBatch(BatchRequest {
        peer: pair.host_id,
        kind: TransferKind::Pull,
        projects: vec![shed],
        send_everything: false,
    });
    let mut last = None;
    for ask in [one, several] {
        pair.sandbox.act(ask);
        last = Some(pending(&pair, last));
        pair.sandbox.act(Action::DismissTransfer);
        wait(&pair.host, "the request to go", |s| s.approvals.is_empty());
    }
}

#[test]
fn a_pull_that_is_denied_says_who_denied_it_and_is_listed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (p, row) = offered(&pair, dh.path(), "garden", true);
    pair.sandbox.act(Action::Prepare(TransferRequest {
        peer: pair.host_id,
        project: p,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    }));
    let ask = pending(&pair, None);
    pair.host.act(Action::AnswerRun(ask, false));
    wait(&pair.sandbox, "the answer", |s| {
        matches!(s.transfer, TransferState::Failed(_))
    });
    let s = pair.sandbox.state();
    let host = s.peers[0].peer.name.clone();
    let TransferState::Failed(stopped) = s.transfer.clone() else {
        panic!("{:?}", s.transfer);
    };
    drop(s);
    let denied = format!("Someone on {host} denied the request.");
    assert_eq!((stopped.said(&host), stopped.place), (denied.clone(), None));
    // No error, as nothing went wrong.
    let warned = format!("Could not prepare the pull: {denied}");
    assert_eq!(last_said(&pair.sandbox), (ActivityKind::Warn, warned));
    // It never started, so it took no time.
    let run = listed(&pair.sandbox, p, row);
    assert_eq!(run, (Outcome::Failed, false, vec![denied]));
}

/// Each project of several, as its own button would have it.
#[test]
fn pulls_of_several_projects_at_once_are_listed_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, garden_row) = offered(&pair, dh.path(), "garden", false);
    let (shed, shed_row) = offered(&pair, dh.path(), "shed", true);
    std::fs::write(dh.path().join("src/garden/plan.txt"), "beds").unwrap();
    pair.sandbox.act(Action::PrepareBatch(BatchRequest {
        peer: pair.host_id,
        kind: TransferKind::Pull,
        projects: vec![garden, shed],
        send_everything: false,
    }));
    let ask = pending(&pair, None);
    pair.host.act(Action::AnswerRun(ask, false));
    let step = |what: &str, is: fn(&BatchStep) -> bool| {
        wait(
            &pair.sandbox,
            what,
            |s| matches!(&s.transfer, TransferState::Batch(b) if is(&b.step)),
        );
        let TransferState::Batch(b) = pair.sandbox.state().transfer.clone() else {
            unreachable!("it was one just now");
        };
        b
    };
    let compared = step("both to be compared", |s| *s == BatchStep::Ready);
    let host = pair.sandbox.state().peers[0].peer.name.clone();
    let denied = format!("Someone on {host} denied the request.");
    assert_eq!(compared.items[1].state, ItemState::LeftOut(denied.clone()));
    let run = listed(&pair.sandbox, shed, shed_row);
    assert_eq!(run, (Outcome::Failed, false, vec![denied]));

    pair.sandbox.act(Action::Execute);
    step("the other to be pulled", |s| {
        matches!(s, BatchStep::Finished { .. })
    });
    let (outcome, timed, said) = listed(&pair.sandbox, garden, garden_row);
    assert_eq!((outcome, timed), (Outcome::Completed, true));
    assert!(said[0].starts_with("garden: Pulled"), "{said:?}");
}
