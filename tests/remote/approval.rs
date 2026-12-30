use crate::chain_support::{chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, ActivityKind, AppCore, RunStatus};
use project_transfer::model::{CommandId, ProjectId};
use uuid::Uuid;

fn gated(pair: &Pair, p: ProjectId) -> CommandId {
    let id = pair.offered(p, "Build", "echo built");
    pair.host.act(Action::EditRemote(
        p,
        id,
        CommandText::new("Build", "echo built"),
        vec![pair.sandbox_id],
        true,
    ));
    pair.host.settle();
    id
}

/// The last thing a copy said, and whether it was a warning.
pub(super) fn last_said(core: &AppCore) -> (ActivityKind, String) {
    let s = core.state();
    let line = s.activity.last().unwrap();
    (line.kind, line.text.clone())
}

pub(super) fn pending(pair: &Pair, previous: Option<Uuid>) -> Uuid {
    wait(&pair.host, "a fresh decision", |s| {
        s.approvals.first().is_some_and(|a| Some(a.id) != previous)
    });
    pair.host.state().approvals[0].id
}

#[test]
fn approval_is_once_per_run_and_edits_invalidate_the_prompt() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let before = pair.host.sounds_played();
    pair.run(p, id, &[]);
    let first = pending(&pair, None);
    assert!(!pair.host.state().command_runs.contains_key(&id));
    pair.host.act(Action::AnswerRun(first, true));
    assert_eq!(pair.finished(id).status, RunStatus::Exited(Some(0)));
    pair.run(p, id, &[]);
    let second = pending(&pair, Some(first));
    pair.host.act(Action::AnswerRun(first, true));
    pair.host.act(Action::AnswerRun(second, false));
    assert!(matches!(pair.finished(id).status, RunStatus::Failed(_)));
    pair.run(p, id, &[]);
    let third = pending(&pair, Some(second));
    pair.host.act(Action::EditCommand(
        p,
        id,
        CommandText::new("Build", "echo changed"),
    ));
    pair.host.act(Action::AnswerRun(third, true));
    assert!(matches!(pair.finished(id).status, RunStatus::Failed(_)));
    assert!(pair.host.state().approvals.is_empty());
    assert_eq!(pair.host.sounds_played() - before, 3, "one for each");
}

#[test]
fn each_remote_chain_step_needs_its_own_approval_and_stop_withdraws_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let release = pair.offered_chain(p, "Release", chain([step(id), step(id)]));
    pair.run(p, release, &[]);
    let first = pending(&pair, None);
    assert_eq!(
        pair.host.state().approvals[0].step_of.as_deref(),
        Some("“Release”")
    );
    pair.host.act(Action::AnswerRun(first, true));
    let second = pending(&pair, Some(first));
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, p, release));
    wait(&pair.host, "withdrawal", |s| s.approvals.is_empty());
    pair.host.act(Action::AnswerRun(second, true));
    assert_ne!(pair.finished(release).status, RunStatus::Exited(Some(0)));
}

/// Part of the chain ran by then, and its output says why it ended.
#[test]
fn a_chain_says_who_denied_a_later_step_of_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let release = pair.offered_chain(p, "Release", chain([step(id), step(id)]));
    let host = pair.sandbox.state().peers[0].peer.name.clone();
    pair.run(p, release, &[]);
    let first = pending(&pair, None);
    pair.host.act(Action::AnswerRun(first, true));
    let second = pending(&pair, Some(first));
    pair.host.act(Action::AnswerRun(second, false));
    let run = pair.finished(release);
    assert_eq!(run.status, RunStatus::Exited(Some(1)));
    let last = run.lines.last().unwrap();
    let denied = format!("Someone on {host} denied the request.");
    assert_eq!((last.stderr, last.text.as_str()), (true, denied.as_str()));
}

#[test]
fn approving_a_chain_once_covers_its_steps_and_retries_for_that_run_only() {
    use crate::chain_support::{again, new_chain};
    use project_transfer::chain::Until;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let steps = chain([again(Until::Count, 2, 0, step(id)), step(id)]);
    let release = pair.offered_chain(p, "Release", steps.clone());
    let mut edit = new_chain(
        pair.host.state().project(p).unwrap(),
        "Release",
        steps,
        &[pair.sandbox_id],
    );
    edit.id = Some(release);
    edit.gated = true;
    pair.host.act(Action::SaveChain(edit.into()));
    pair.host
        .act(Action::SetRemoteTimeout(3.try_into().unwrap()));
    pair.host.settle();
    pair.run(p, release, &[]);
    let first = pending(&pair, None);
    let ask = pair.host.state().approvals[0].clone();
    assert!(ask.chain.is_some());
    assert!(
        (165..=180).contains(
            &ask.expires
                .saturating_duration_since(std::time::Instant::now())
                .as_secs()
        )
    );
    pair.host.act(Action::AnswerRun(first, true));
    let ran = pair.finished(release);
    assert_eq!(ran.status, RunStatus::Exited(Some(0)));
    assert_eq!(
        ran.lines
            .iter()
            .filter(|l| l.text.trim() == "built")
            .count(),
        3
    );
    use project_transfer::{core::Outcome, model::groups::Row};
    let host = pair.host.state().history.clone();
    let mut chain = host.recent(p, Row::Here(release));
    assert_eq!(chain.next().unwrap().outcome, Outcome::Exited(0));
    assert!(chain.next().is_none());
    let steps: Vec<_> = host.recent(p, Row::Here(id)).collect();
    assert_eq!(steps.len(), 3);
    assert!(
        steps
            .iter()
            .all(|r| r.source.contains("Release") && r.outcome == Outcome::Exited(0))
    );
    let caller = pair.sandbox.state().history.clone();
    let row = Row::There(pair.host_id, release);
    assert_eq!(
        caller.recent(p, row).next().unwrap().outcome,
        Outcome::Exited(0)
    );
    pair.run(p, release, &[]);
    let second = pending(&pair, Some(first));
    pair.host.act(Action::AnswerRun(second, false));
    assert!(matches!(
        pair.finished(release).status,
        RunStatus::Failed(_)
    ));
}

/// Nothing else on the computer that asks says why the run doesn't start.
#[test]
fn the_asking_computer_says_that_someone_there_has_to_approve_the_run() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let (id, free) = (gated(&pair, p), pair.offered(p, "Test", "echo fine"));
    let host = pair.sandbox.state().peers[0].peer.name.clone();
    wait(&pair.sandbox, "word of the gate", |s| {
        let known = &s.remote_commands[&pair.host_id];
        known.iter().any(|c| c.id == id && c.gated)
    });
    pair.run(p, id, &[]);
    let ask = pending(&pair, None);
    let run = pair.sandbox.state().remote_runs[&(pair.host_id, p, id)].clone();
    assert!(run.waiting && run.gated, "{run:?}");
    let asked =
        format!("Asked {host} to run `Build` in `garden`. Someone there has to approve it first.");
    assert_eq!(last_said(&pair.sandbox), (ActivityKind::Info, asked));
    pair.host.act(Action::AnswerRun(ask, true));
    assert_eq!(pair.finished(id).status, RunStatus::Exited(Some(0)));

    pair.run(p, free, &[]);
    assert!(said(
        &pair.sandbox,
        &format!("Running `Test` in `garden` on {host}.")
    ));
    assert!(!pair.finished(free).gated);
}

/// Nothing went wrong on either computer, so it reads as no error, and it
/// names who said no.
#[test]
fn a_run_that_was_denied_says_by_whom_and_is_no_error() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let host = pair.sandbox.state().peers[0].peer.name.clone();
    pair.run(p, id, &[]);
    let ask = pending(&pair, None);
    pair.host.act(Action::AnswerRun(ask, false));
    let denied = format!("Someone on {host} denied the request.");
    let status = RunStatus::Failed(denied.clone());
    assert_eq!(pair.finished(id).status, status);
    let said = format!("`Build` in `garden` did not run. {denied}");
    assert_eq!(last_said(&pair.sandbox), (ActivityKind::Warn, said));
}

#[test]
fn whoever_denies_a_run_is_not_warned_of_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let asker = pair.host.state().peers[0].peer.name.clone();
    pair.run(p, id, &[]);
    let ask = pending(&pair, None);
    pair.host.act(Action::AnswerRun(ask, false));
    pair.finished(id);
    let denied = format!("Denied {asker}'s request to run `Build`.");
    assert_eq!(last_said(&pair.host), (ActivityKind::Info, denied));
    assert!(!said(&pair.host, "Turned away"));
}

#[test]
fn rate_limits_are_checked_on_the_host_before_approval_and_denials_cost_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let id = gated(&pair, p);
    let mut text = CommandText::new("Build", "echo built");
    text.minimum_s = std::num::NonZeroU32::new(600);
    pair.host.act(Action::EditCommand(p, id, text));
    pair.host.settle();
    pair.run(p, id, &[]);
    let first = pending(&pair, None);
    pair.host.act(Action::AnswerRun(first, false));
    assert!(matches!(pair.finished(id).status, RunStatus::Failed(_)));
    pair.run(p, id, &[]);
    let second = pending(&pair, Some(first));
    pair.host.act(Action::AnswerRun(second, true));
    assert_eq!(pair.finished(id).status, RunStatus::Exited(Some(0)));
    let before = pair.host.sounds_played();
    pair.run(p, id, &[]);
    let RunStatus::Failed(why) = pair.finished(id).status else {
        panic!("an early run started");
    };
    assert!(
        why.contains("rate limit") && why.contains("Try again in"),
        "{why}"
    );
    // It never started, and nothing went wrong on either computer.
    let (kind, text) = last_said(&pair.sandbox);
    let host = pair.sandbox.state().peers[0].peer.name.clone();
    let start =
        format!("`Build` in `garden` did not run on {host} because of its rate limit there.");
    assert!(
        text.starts_with(&start) && text.contains(" Try again in "),
        "{text}"
    );
    assert_eq!(kind, ActivityKind::Warn);
    assert_eq!(pair.host.sounds_played(), before);
    assert!(pair.host.state().approvals.is_empty());
}
