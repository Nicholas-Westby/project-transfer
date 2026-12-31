//! A continuous push or pull where the other computer allows it for one
//! project alone, by Push files or Pull files.

use crate::core_support::batch::{project, read};
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, FileGrant, RunStatus, UiState};
use project_transfer::model::groups::Row;
use project_transfer::model::{CommandId, Direction, Permissions};
use project_transfer::remote_commands::{self, PULL_FILES, PUSH_FILES, Stops};
use std::time::Duration;

const PLAN: &[(&str, &str)] = &[("plan.md", "one")];

/// B's command that lets A do it with the project, and A is let do nothing
/// else there.
fn granted(t: &Two, kind: &str) -> CommandId {
    t.b_allows(Permissions::default());
    let who = vec![t.a_id];
    t.b.act(match kind {
        PUSH_FILES => Action::LetPushFiles(t.web, who),
        _ => Action::LetPullFiles(t.web, who),
    });
    t.b.settle();
    grant(t, kind)
}

fn grant(t: &Two, kind: &str) -> CommandId {
    let s = t.b.state();
    let mut all = s.project(t.web).unwrap().commands.iter();
    let of = |c: &&project_transfer::model::Command| remote_commands::builtin(c) == Some(kind);
    all.find(of).expect("the command").id
}

#[test]
fn push_files_is_leave_enough_until_it_is_taken_back() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), PLAN);
    let command = granted(&t, PUSH_FILES);
    let id = t.on(Direction::Push);
    for text in ["two", "and three", "and four of them"] {
        save(&t.here.join("plan.md"), text);
        arrives(&t.there.join("plan.md"), text);
        t.waits(id);
    }
    // All of it is one use of the command there, as it is one here.
    let uses = |s: &UiState| s.history.recent(t.web, Row::Here(command)).count();
    assert_eq!(uses(&t.b.state()), 0, "it goes on");
    t.b.act(Action::LetPushFiles(t.web, vec![]));
    t.b.settle();
    let (status, _) = t.over(id);
    assert!(matches!(&status, RunStatus::Failed(_)), "{status:?}");
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
    wait(&t.b, "one entry of its history", |s| uses(s) == 1);
    save(&t.here.join("plan.md"), "five");
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert_eq!(read(&t.there.join("plan.md")), "and four of them");
}

#[test]
fn pull_files_is_leave_enough_until_it_is_taken_back() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), PLAN);
    granted(&t, PULL_FILES);
    let id = t.on(Direction::Pull);
    save(&t.there.join("plan.md"), "two");
    arrives(&t.here.join("plan.md"), "two");
    t.waits(id);
    t.b.act(Action::LetPullFiles(t.web, vec![]));
    t.b.settle();
    let (status, _) = t.over(id);
    assert!(matches!(&status, RunStatus::Failed(_)), "{status:?}");
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
}

/// It hears why, and not only that it is over there.
#[test]
fn a_computer_that_is_unpaired_ends_what_it_has_on_there() {
    for direction in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), PLAN);
        let id = t.on(direction);
        t.b.act(Action::Unpair(t.a_id));
        wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
        let (status, _) = t.over(id);
        let RunStatus::Failed(why) = status else {
            panic!("{status:?}: {:#?}", t.printed(id));
        };
        assert!(why.contains("These computers aren't paired."), "{why}");
        save(&t.here.join("late.md"), "late");
        std::thread::sleep(Duration::from_millis(300));
        assert!(!t.there.join("late.md").exists());
    }
}

/// Nobody there would say yes to each save, and nobody is asked.
#[test]
fn one_that_asks_each_time_starts_nothing_and_asks_nobody() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), PLAN);
    t.b_allows(Permissions::default());
    for direction in [Direction::Push, Direction::Pull] {
        let push = direction == Direction::Push;
        let asks = FileGrant {
            computers: vec![t.a_id],
            description: String::new(),
            gated: true,
            minimum_s: None,
        };
        t.b.act(Action::ConfigureFiles(t.web, push, asks));
        t.b.settle();
        let id = t.command(direction, Stops::IdleHour);
        t.run(id);
        let (RunStatus::Failed(why), _) = t.over(id) else {
            panic!("it is on")
        };
        let name = t.b_name();
        let does = if push { "push" } else { "pull" };
        let start = format!("Someone on {name} has to approve each {does} of garden");
        assert!(why.starts_with(&start), "{why}");
        assert!(t.b.state().continuous.is_empty());
        assert!(t.b.state().approvals.is_empty());
    }
}

/// What lets it into one project lets it into no other.
#[test]
fn a_command_of_another_project_is_no_leave() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), PLAN);
    t.b_allows(Permissions::default());
    let other = project(&t.b, db.path(), "notes", &[("a.md", "a")]);
    t.b.act(Action::LetPushFiles(other, vec![t.a_id]));
    t.b.act(Action::LetPullFiles(other, vec![t.a_id]));
    t.b.settle();
    for direction in [Direction::Push, Direction::Pull] {
        let id = t.command(direction, Stops::IdleHour);
        t.run(id);
        let (status, _) = t.over(id);
        assert!(matches!(&status, RunStatus::Failed(_)), "{status:?}");
        assert!(t.b.state().continuous.is_empty());
    }
}
