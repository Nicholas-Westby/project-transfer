//! A chain's step that waits for the other computer's user to approve it:
//! nobody else waits with it, and what was changed meanwhile isn't copied by
//! what stood before.

use crate::chain_support::{chain, step};
use crate::chains_tasks::{Two, text, two};
use crate::core_support::{NONE, wait};
use project_transfer::chain::Task;
use project_transfer::core::{Action, ChainEdit, FileGrant, RunStatus};
use project_transfer::model::CommandId;

/// Both ways need a grant, and the pull an approval too.
fn asked_for_a_pull() -> (Two, CommandId) {
    let two = two();
    two.allows(NONE);
    two.gated();
    std::fs::write(two.there.join("two.txt"), "2").unwrap();
    let pull = two.offered(chain([
        step(two.task(Task::PullFiles)),
        step(two.task(Task::Environment)),
    ]));
    two.pair.run(two.garden, pull, &[]);
    wait(&two.pair.sandbox, "the request", |s| {
        !s.approvals.is_empty()
    });
    (two, pull)
}

fn approve(two: &Two) {
    let there = &two.pair.sandbox;
    let asked = there.state().approvals[0].id;
    there.act(Action::AnswerRun(asked, true));
}

#[test]
fn a_copy_of_another_chain_does_not_wait_for_it() {
    let (two, pull) = asked_for_a_pull();
    let grant = FileGrant {
        computers: vec![two.pair.host_id],
        ..Default::default()
    };
    let there = &two.pair.sandbox;
    there.act(Action::ConfigureFiles(two.garden, true, grant));
    there.settle();
    std::fs::write(two.here.join("one.txt"), "1 more").unwrap();
    // To a push it is a change that was made there.
    let new = two.there.join("two.txt");
    std::fs::remove_file(&new).unwrap();
    let push = two
        .pair
        .offered_chain(two.garden, "Send", chain([step(two.task(Task::PushFiles))]));
    let (status, told) = two.asked(push);
    assert_eq!(status, RunStatus::Exited(Some(0)), "{told}");
    let one = std::fs::read_to_string(two.there.join("one.txt")).unwrap();
    assert_eq!(one, "1 more");
    assert_eq!(there.state().approvals.len(), 1);
    std::fs::write(&new, "2").unwrap();
    approve(&two);
    let run = two.pair.finished(pull);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{}", text(&run));
    assert!(two.here.join("two.txt").exists());
}

#[test]
fn a_step_that_was_replaced_meanwhile_copies_nothing() {
    let (two, pull) = asked_for_a_pull();
    let steps = chain([
        step(two.task(Task::Environment)),
        step(two.task(Task::Environment)),
    ]);
    let host = &two.pair.host;
    let s = host.state();
    let p = s.project(two.garden).unwrap();
    let c = p.commands.iter().find(|c| c.id == pull).unwrap();
    let edit = ChainEdit {
        project: two.garden,
        id: Some(pull),
        name: c.label.clone(),
        description: c.description.clone(),
        seen: steps.texts(&s.projects, p),
        steps,
        computers: vec![two.pair.sandbox_id],
        gated: false,
        minimum_s: None,
        share: false,
    };
    drop(s);
    host.act(Action::SaveChain(edit.into()));
    host.settle();
    approve(&two);
    let run = two.pair.finished(pull);
    let told = text(&run);
    assert_ne!(run.status, RunStatus::Exited(Some(0)), "{told}");
    assert!(told.contains("changed while it ran"), "{told}");
    assert!(!two.here.join("two.txt").exists());
}

#[test]
fn a_project_whose_folder_moved_meanwhile_gets_nothing_in_either() {
    let (two, pull) = asked_for_a_pull();
    let moved = two.here.parent().unwrap().join("moved");
    std::fs::create_dir(&moved).unwrap();
    let host = &two.pair.host;
    let folder = host.state().project(two.garden).unwrap().folders[0].id;
    host.act(Action::SetFolderPath(two.garden, folder, moved.clone()));
    host.settle();
    approve(&two);
    let run = two.pair.finished(pull);
    let told = text(&run);
    assert_ne!(run.status, RunStatus::Exited(Some(0)), "{told}");
    assert!(told.contains("changed while it ran"), "{told}");
    assert!(!two.here.join("two.txt").exists());
    assert_eq!(std::fs::read_dir(&moved).unwrap().count(), 0);
}
