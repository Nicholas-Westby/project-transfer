//! A chain's rate limit and its commands' limits work independently.

use super::chains::{did, done, edit_of, run, save, setup};
use super::*;
use crate::chain::testing::{chain, step};
use crate::chain::{Args, Until};
use crate::commands::command_hash;
use std::num::NonZeroU32;

#[test]
fn a_rate_limit_stops_the_first_early_retry_and_applies_to_a_direct_run_too() {
    let (f, p) = setup(&["echo '> once'", "echo '> never'"]);
    let first = &p.commands[0];
    let mut text = first.text();
    text.minimum_s = NonZeroU32::new(600);
    f.act(Action::EditCommand(p.id, first.id, text));
    let p = f.project();
    let steps = chain([
        step(first.id).times(Until::Count, 2),
        step(p.commands[1].id).on(crate::chain::When::Failure),
    ]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default(); 2]));
    let RunStatus::Failed(why) = done(&f, c.id) else {
        panic!("a refused retry should end the chain");
    };
    assert!(why.contains("rate limit"), "{why}");
    assert_eq!(did(&f, c.id), "once");
    f.act(Action::RunCommand(
        p.id,
        first.id,
        Some(command_hash(first)),
        vec![],
        vec![],
    ));
    assert!(f.last_activity().text.contains("Try again in"));
    assert!(!f.core.state().command_runs.contains_key(&first.id));
}

#[test]
fn a_whole_chains_rate_limit_counts_the_chain_once() {
    let (f, p) = setup(&["echo '> ran'"]);
    let steps = chain([step(p.commands[0].id).times(Until::Count, 2)]);
    let mut edit = edit_of(&p, None, steps);
    edit.minimum_s = NonZeroU32::new(600);
    f.act(Action::SaveChain(edit.into()));
    let c = &f.store().load_projects().unwrap()[0].commands[1];
    let start = || f.act(run(&p, c, vec![Args::default()]));
    start();
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    assert_eq!(did(&f, c.id), "ran ran");
    wait_until(&f.core, "the chain to release its turn", |_| {
        !f.core.core.runs.running(c.id)
    });
    start();
    assert!(f.last_activity().text.contains("rate limit"));
}

#[test]
fn linking_projects_keeps_the_last_start_under_the_new_id() {
    use super::paired::{at, id, pair};

    let (a, p) = setup(&["echo done"]);
    let b = Fixture::new();
    pair(&a, &b, Some(at(&b)), None);
    pair(&b, &a, Some(at(&a)), None);
    let theirs = b.create(&p.name, "app").id;
    assert_ne!(p.id, theirs);

    let c = &p.commands[0];
    let mut text = c.text();
    text.minimum_s = NonZeroU32::new(600);
    a.act(Action::EditCommand(p.id, c.id, text));
    let run = |project| {
        a.act(Action::RunCommand(
            project,
            c.id,
            Some(command_hash(c)),
            vec![],
            vec![],
        ));
    };
    run(p.id);
    assert_eq!(done(&a, c.id), RunStatus::Exited(Some(0)));
    a.act(Action::SelectPeer(id(&b)));
    a.act(Action::SyncDetails(p.id));
    wait_until(&a.core, "the project to take its peer's id", |s| {
        s.project(theirs).is_some()
            && s.activity
                .iter()
                .any(|line| line.text.starts_with("Synced details"))
    });
    assert_eq!(a.project().commands[0].minimum_s, NonZeroU32::new(600));
    run(theirs);
    assert!(a.last_activity().text.contains("rate limit"));
}
