//! Whether a continuous push or pull starts at all, and how one ends: on
//! either computer, by itself, and with the app.

use crate::core_support::batch::{project, read};
use crate::core_support::continuous::*;
use crate::core_support::door::Door;
use crate::core_support::{start_paced, wait};
use project_transfer::core::{Action, ActivityKind, RunStatus};
use project_transfer::model::{Direction, Permissions};
use project_transfer::remote_commands::{Continuous, Stops};
use std::time::Duration;

/// Why one of A's, just run, didn't start.
fn refused(t: &Two, direction: Direction) -> String {
    let id = t.command(direction, Stops::IdleHour);
    t.run(id);
    let (status, _) = t.over(id);
    let RunStatus::Failed(why) = status else {
        panic!("{status:?}")
    };
    assert!(t.b.state().continuous.is_empty(), "B never hears of it");
    let said = activity(&t.a).pop().unwrap();
    assert!(said.starts_with("Could not keep pu"), "{said}");
    assert!(said.replace('`', "").ends_with(&why), "{said}");
    // Only Activity sets a name in mono by these.
    assert!(!why.contains('`'));
    assert_eq!(t.printed(id), [format!("Didn't start. {why}")]);
    let took = t.a.state().command_runs[&id].clock.read();
    assert_eq!(took, None, "it was never on");
    why
}

#[test]
fn a_project_the_other_computer_has_not_got_is_pushed_once_first() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = paired_with(da.path(), db.path(), &[("plan.md", "one")], quick());
    let name = t.b_name();
    let why = refused(&t, Direction::Push);
    let said = format!("{name} doesn't have garden yet. Push it there once first.");
    assert_eq!(why, said);
    assert!(!t.there.exists(), "it made no folder there");
    // After that, the same command goes.
    t.transfer(Direction::Push);
    let id = t.a.state().project(t.web).unwrap().commands[0].id;
    t.run(id);
    t.waits(id);
}

/// Each has a project of that name, with files of its own.
#[test]
fn two_copies_that_never_met_are_no_start() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    // The record of what both held is gone, as after a restore elsewhere.
    for d in [&da, &db] {
        let _ = std::fs::remove_dir_all(d.path().join("home/baselines"));
    }
    save(&t.there.join("plan.md"), "theirs");
    save(&t.here.join("plan.md"), "mine and longer");
    let why = refused(&t, Direction::Push);
    assert!(why.contains("Push the project once first"), "{why}");
    assert_eq!(read(&t.there.join("plan.md")), "theirs");
}

#[test]
fn without_the_permission_it_says_where_to_change_that() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    t.b_allows(Permissions {
        may_push_to_me: false,
        may_pull_from_me: true,
    });
    let why = refused(&t, Direction::Push);
    let name = t.b_name();
    assert!(why.contains(&name) && why.contains("push"), "{why}");
    // The other way is allowed.
    let id = t.on(Direction::Pull);
    // And ends once it isn't any more.
    t.b_allows(Permissions {
        may_push_to_me: false,
        may_pull_from_me: false,
    });
    let (status, state) = t.over(id);
    assert!(matches!(&status, RunStatus::Failed(_)), "{status:?}");
    assert!(state.unwrap().starts_with("Stopped at "));
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
    let there = activity(&t.b);
    let a = t.a_name();
    let over = format!("The continuous pull of `garden` that {a} had on is over");
    assert!(there.iter().any(|l| l.starts_with(&over)), "{there:#?}");
}

#[test]
fn it_ends_by_itself_once_nothing_changed_for_long_enough() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut pace = quick();
    pace.minute = Duration::from_millis(60);
    let t = two_with(da.path(), db.path(), &[("plan.md", "one")], pace);
    // Four hours, 14.4 s here, as one that never ends would show nothing.
    let long = t.command(Direction::Pull, Stops::Idle(240));
    t.run(long);
    t.waits(long);
    let id = t.command(Direction::Push, Stops::Idle(15));
    t.run(id);
    let (status, state) = t.over(id);
    assert_eq!(status, RunStatus::Exited(None));
    let state = state.unwrap();
    assert!(
        state.ends_with(": nothing changed for 15 minutes"),
        "{state}"
    );
    let said = t.printed(id);
    let last = "Stopped by itself: nothing changed for 15 minutes.";
    assert_eq!(said.last().unwrap(), last);
    assert!(t.a.state().ongoing(long).is_some());
}

#[test]
fn a_change_keeps_it_on() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut pace = quick();
    pace.minute = Duration::from_millis(200);
    let t = two_with(da.path(), db.path(), &[("plan.md", "one")], pace);
    // 3 s without a change.
    let id = t.command(Direction::Push, Stops::Idle(15));
    t.run(id);
    t.waits(id);
    let start = std::time::Instant::now();
    let mut n = 0;
    while start.elapsed() < Duration::from_secs(5) {
        n += 1;
        save(&t.here.join("plan.md"), &format!("save {n}"));
        arrives(&t.there.join("plan.md"), &format!("save {n}"));
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(t.a.state().ongoing(id).is_some(), "{:#?}", t.printed(id));
    t.over(id);
}

#[test]
fn closing_the_app_ends_it_on_the_other_computer_too() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    let name = t.b_name();
    let a_name = t.a_name();
    // B closes: A says so.
    let Two {
        a, b, web, door, ..
    } = t;
    drop(b);
    wait(&a, "A to end it", |s| s.continuous.is_empty());
    let last = printed(&a, id).pop().unwrap();
    assert_eq!(
        last,
        format!("Stopped: Project Transfer was closed on {name}.")
    );
    drop(door);

    // And A, with B back: B hears of it, and A's next start tells its user.
    let b = start_paced(db.path(), quick(), false);
    let again = Door::to(&b);
    a.act(Action::AddByAddress(again.at.to_string()));
    wait(&a, "B to be back", |s| s.peers[0].online);
    a.act(Action::RunContinuous(web, id));
    wait(&b, "B to show it", |s| s.continuous.len() == 1);
    drop(a);
    wait(&b, "B to hear of the end", |s| s.continuous.is_empty());
    let said = activity(&b).pop().unwrap();
    let end = format!("{a_name} ended its continuous push of `garden`.");
    assert!(said.starts_with(&end), "{said}");
    let a = start_paced(da.path(), quick(), true);
    let said = format!(
        "The continuous push of `garden` to {name} stopped when Project Transfer closed. Run it \
         again to go on."
    );
    wait(&a, "A to say so", |s| {
        s.activity.iter().any(|l| l.text == said)
    });
    assert!(a.state().continuous.is_empty(), "it never starts by itself");
    assert!(a.state().command_runs.is_empty());
    // It is said once.
    drop(a);
    let a = start_paced(da.path(), quick(), true);
    a.settle();
    assert!(!activity(&a).contains(&said));
}

/// The other computer shows it before this one hears that it does.
#[test]
fn one_that_ends_before_the_first_answer_is_over_there_too() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.command(Direction::Push, Stops::IdleHour);
    let end = format!("{} ended its continuous push of `garden`.", t.a_name());
    let Two {
        a, b, web, door, ..
    } = t;
    door.answers_late(150);
    a.act(Action::RunContinuous(web, id));
    wait(&b, "B to show it", |s| s.continuous.len() == 1);
    door.answers_late(0);
    drop(a);
    wait(&b, "B to hear of the end", |s| s.continuous.is_empty());
    let said = activity(&b).pop().unwrap();
    assert!(said.starts_with(&end), "{said}");
}

#[test]
fn what_it_goes_by_can_change_while_it_is_on() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    // Its description is nothing that it goes by.
    let set = Continuous {
        direction: Direction::Push,
        with: Some(t.b_id),
        stops: Stops::Never,
    };
    let edit = |set| Action::ContinuousCommand(t.web, Some(id), set, "For the plan".into());
    t.a.act(edit(set));
    t.a.settle();
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
    t.settles(id);
    assert!(t.a.state().ongoing(id).is_some());
    t.a.act(Action::DeleteCommand(t.web, id));
    wait(&t.a, "it to end with its command", |s| {
        s.continuous.is_empty()
    });
    let said = activity(&t.a);
    let end = "as it changes: the command was deleted. It sent 1 file in 1 push.";
    let mut said = said.iter().map(|l| without_doubt(l));
    assert!(said.any(|l| l.ends_with(end)), "{:#?}", activity(&t.a));

    let id = t.on(Direction::Push);
    t.a.act(Action::Unpair(t.b_id));
    wait(&t.a, "it to end with the pairing", |s| {
        s.continuous.is_empty()
    });
    let p = t.a.state().project(t.web).unwrap().clone();
    let c = p.commands.iter().find(|c| c.id == id).unwrap();
    assert_eq!(Continuous::of(c).unwrap().with, None);
    t.a.act(Action::RunContinuous(t.web, id));
    wait(&t.a, "it to ask for a computer", |s| {
        let last = s.activity.last().unwrap();
        let why = "Continuous push has no computer to work with. Choose Edit on its row.";
        last.kind == ActivityKind::Error && last.text == why
    });
}

#[test]
fn one_for_each_computer_and_direction() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.command(Direction::Push, Stops::IdleHour);
    t.command(Direction::Pull, Stops::IdleHour);
    let set = Continuous {
        direction: Direction::Push,
        with: Some(t.b_id),
        stops: Stops::Never,
    };
    let add = |set| Action::ContinuousCommand(t.web, None, set, String::new());
    t.a.act(add(set));
    t.a.settle();
    let commands = |t: &Two| t.a.state().project(t.web).unwrap().commands.len();
    assert_eq!(commands(&t), 2);
    let said = activity(&t.a).pop().unwrap();
    assert!(said.contains("already has a Continuous push"), "{said}");
    t.a.act(add(Continuous { with: None, ..set }));
    t.a.settle();
    assert_eq!(commands(&t), 2);
    // Run twice it is on once.
    t.run(id);
    t.run(id);
    t.waits(id);
    assert_eq!(t.a.state().continuous.len(), 1);
    // Another project has its own.
    let more = project(&t.a, da.path(), "more", &[("a.txt", "a")]);
    t.a.act(Action::ContinuousCommand(more, None, set, String::new()));
    t.a.settle();
    assert_eq!(t.a.state().project(more).unwrap().commands.len(), 1);
}
