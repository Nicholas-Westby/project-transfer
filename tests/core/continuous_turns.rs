//! What a continuous push or pull does when something is in its way, and
//! what it leaves behind on the computer it writes to.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::kept::keep;
use crate::core_support::wait;
use project_transfer::core::{Action, OnNow, Outcome, TransferState};
use project_transfer::model::Direction;
use project_transfer::model::groups::Row;
use project_transfer::transfer::check::Found;
use std::time::Duration;

#[test]
fn a_transfer_that_is_open_goes_first() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    save(&t.there.join("new.md"), "theirs");
    t.a.act(Action::Prepare(t.ask(Direction::Pull)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    save(&t.here.join("plan.md"), "two");
    wait(&t.a, "it to give way", |s| {
        s.ongoing(id).is_some_and(|o| o.now == OnNow::GivesWay)
    });
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(read(&t.there.join("plan.md")), "one");
    t.a.act(Action::Execute);
    // Its result can stay open for as long as its user likes.
    arrives(&t.there.join("plan.md"), "two");
    let s = t.a.state();
    assert!(matches!(s.transfer, TransferState::Finished(_)));
    drop(s);
    assert_eq!(read(&t.here.join("new.md")), "theirs");
}

#[test]
fn a_pass_under_way_makes_room_for_a_transfer_and_goes_on_after_it() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(
        da.path(),
        db.path(),
        &[("plan.md", "one"), ("film.bin", "x")],
    );
    let id = t.on(Direction::Push);
    // Some seconds, which are told of.
    t.door.slow(20);
    let film = "0123456789abcdef".repeat(2 << 20);
    save(&t.here.join("film.bin"), &film);
    wait(&t.a, "the file to be on its way", |s| {
        s.ongoing(id)
            .is_some_and(|o| matches!(o.now, OnNow::Moving { files: 1, .. }))
    });
    t.a.act(Action::Prepare(t.ask(Direction::Push)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    assert_eq!(
        read(&t.there.join("film.bin")),
        "x",
        "no half of it is there"
    );
    t.door.slow(0);
    t.a.act(Action::DismissTransfer);
    arrives(&t.there.join("film.bin"), &film);
    // Nobody is told of the pass that made room, only of what went.
    t.waits(id);
    assert_eq!(t.printed(id), [&*t.nothing_yet(), "Pushed film.bin."]);
}

#[test]
fn it_waits_for_a_computer_that_is_away() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    t.door.close();
    save(&t.here.join("plan.md"), "two");
    wait(&t.a, "it to say so", |s| {
        s.ongoing(id).is_some_and(|o| o.now == OnNow::Offline)
    });
    save(&t.here.join("plan.md"), "three");
    let there = t.b.state().continuous.len();
    assert_eq!(there, 1, "it isn't over there yet");
    wait(&t.b, "B to give it up", |s| s.continuous.is_empty());
    let a = t.a_name();
    let lost = format!(
        "Nothing was heard of {a} for a while, so its continuous push of `garden` is over here."
    );
    assert!(activity(&t.b).iter().any(|l| l.starts_with(&lost)));
    t.door.open();
    arrives(&t.there.join("plan.md"), "three");
    t.waits(id);
    // It shows there again, too.
    wait(&t.b, "B to show it again", |s| s.continuous.len() == 1);
    let name = t.b_name();
    let said = t.printed(id);
    let away = format!("{name} can't be reached. It goes on once it is back.");
    let mut lines = said.iter();
    assert!(lines.any(|l| *l == away), "{said:#?}");
    assert!(lines.any(|l| *l == format!("{name} is back.")), "{said:#?}");
    assert_eq!(said.iter().filter(|l| **l == away).count(), 1, "{said:#?}");
}

#[test]
fn a_file_that_cannot_be_written_is_tried_again_without_a_change() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("a/plan.md", "one"), ("b.md", "b")]);
    let id = t.on(Direction::Push);
    let kept = keep(&t.there.join("a/plan.md"));
    save(&t.here.join("a/plan.md"), "two");
    save(&t.here.join("b.md"), "bb");
    arrives(&t.there.join("b.md"), "bb");
    t.says(id, "Couldn't push a/plan.md: ");
    wait(&t.a, "the file to be counted", |s| {
        s.ongoing(id)
            .is_some_and(|o| o.stuck == 1 && o.needs_a_look())
    });
    std::thread::sleep(Duration::from_millis(300));
    let said = t.printed(id);
    let tries = said.iter().filter(|l| l.starts_with("Couldn't")).count();
    assert_eq!(tries, 1, "once for each reason: {said:#?}");
    drop(kept);
    arrives(&t.there.join("a/plan.md"), "two");
    wait(&t.a, "nothing to be stuck", |s| {
        s.ongoing(id).is_some_and(|o| o.stuck == 0)
    });
}

#[test]
fn the_receiving_computer_keeps_what_was_there_first_and_not_each_save() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(
        da.path(),
        db.path(),
        &[("plan.md", "first"), ("old.md", "x")],
    );
    let id = t.on(Direction::Push);
    for n in 0..5 {
        save(&t.here.join("plan.md"), &format!("save {n}"));
        arrives(&t.there.join("plan.md"), &format!("save {n}"));
    }
    std::fs::remove_file(t.here.join("old.md")).unwrap();
    until("the removal to go", || !t.there.join("old.md").exists());
    t.waits(id);
    t.b.act(Action::ShowRecovery);
    wait(&t.b, "the versions to be read", |s| {
        let kept = s.recovery.as_ref().map(|l| l.versions.len());
        kept == Some(2)
    });
    let list = t.b.state().recovery.clone().unwrap();
    let kept: Vec<_> = list.versions.iter().map(|v| (&*v.rel, v.size)).collect();
    assert_eq!(kept, [("old.md", 1), ("plan.md", 5)]);

    // All of it is one entry in the inbox, and two lines in Activity.
    wait(&t.b, "B to hear of the removal", |s| {
        s.arrivals.first().is_some_and(|a| a.removed == 1)
    });
    let s = t.b.state().clone();
    // The first is the ordinary push before.
    assert_eq!(s.arrivals.len(), 2, "{:#?}", s.arrivals);
    let all = &s.arrivals[0];
    assert_eq!(
        (all.files, all.removed, all.kept, all.asked),
        (5, 1, 2, false)
    );
    let theirs = &s.continuous[0];
    assert_eq!((theirs.files, theirs.passes), (6, 6));
    let a = t.a_name();
    let lines = activity(&t.b);
    let of = lines.iter().skip_while(|l| !l.contains("as it changes"));
    let of: Vec<_> = of.collect();
    assert_eq!(
        of,
        [&format!("{a} is pushing `garden` here as it changes.")]
    );

    // Taken off the inbox, it doesn't come back with the next save. By the
    // time that B counts the one after that, it is done with that one.
    t.b.act(Action::DismissArrivals(vec![all.id]));
    for (text, passes) in [("after", 7), ("later", 8)] {
        save(&t.here.join("plan.md"), text);
        arrives(&t.there.join("plan.md"), text);
        wait(&t.b, "B to count the pass", |s| {
            s.continuous.first().is_some_and(|c| c.passes == passes)
        });
    }
    assert_eq!(t.b.state().arrivals.len(), 1);
}

#[test]
fn what_a_pull_brings_is_one_arrival_that_was_asked_for() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "first")]);
    let id = t.on(Direction::Pull);
    for n in 0..3 {
        save(&t.there.join("plan.md"), &format!("save {n}"));
        arrives(&t.here.join("plan.md"), &format!("save {n}"));
    }
    wait(&t.a, "the entry", |s| {
        let all: Vec<_> = s.arrivals.iter().map(|a| (a.files, a.asked)).collect();
        all == [(3, true)]
    });
    assert!(
        t.b.state().arrivals.iter().all(|a| a.files == 1),
        "the push"
    );
    wait(&t.b, "B to count what left", |s| {
        s.continuous
            .first()
            .is_some_and(|o| (o.files, o.passes) == (3, 3))
    });
    t.a.act(Action::StopCommand(id));
    t.over(id);
    t.a.act(Action::ShowRecovery);
    wait(&t.a, "the one version to be read", |s| {
        s.recovery.as_ref().is_some_and(|l| l.versions.len() == 1)
    });
}

#[test]
fn a_continuous_pull_that_only_removes_a_file_counts_it() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Keep a second file. An empty source could mean a disconnected disk.
    let t = two(
        da.path(),
        db.path(),
        &[("plan.md", "first"), ("old.md", "x")],
    );
    let id = t.on(Direction::Pull);
    std::fs::remove_file(t.there.join("old.md")).unwrap();
    wait(&t.a, "the entry to count a removal", |s| {
        s.arrivals
            .first()
            .is_some_and(|a| a.asked && a.files == 0 && a.removed == 1)
    });
    assert!(!t.here.join("old.md").exists());
    t.a.act(Action::StopCommand(id));
    t.over(id);
}

#[test]
fn the_history_has_it_as_one_run() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    let past = |t: &Two| {
        let s = t.a.state();
        let all: Vec<_> = s.history.recent(t.web, Row::Here(id)).cloned().collect();
        all
    };
    assert_eq!(past(&t)[0].outcome, Outcome::Running);
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
    t.settles(id);
    t.a.act(Action::StopCommand(id));
    t.over(id);
    let [run] = &past(&t)[..] else { panic!() };
    assert_eq!(run.outcome, Outcome::Stopped);
    let lines: Vec<_> = run.output.lines().map(|l| l.text.clone()).collect();
    assert!(lines[0].ends_with(&t.nothing_yet()), "{lines:?}");
    assert!(lines[1].ends_with("Pushed plan.md."), "{lines:?}");
    assert!(lines[2].ends_with("Stopped."), "{lines:?}");
    // Its clock stands still, and its output shows the same time.
    let ran = run.clock.read();
    let shown = t.a.state().command_runs[&id].clock.read();
    assert_eq!(ran, shown);
}

#[test]
fn checks_and_passes_leave_each_other_alone() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    t.a.act(Action::Star(t.web, true));
    let id = t.on(Direction::Push);
    for n in 0..10 {
        save(&t.here.join("plan.md"), &format!("save {n}"));
        t.a.act(Action::CheckChanges(Some(t.web)));
        std::thread::sleep(Duration::from_millis(40));
    }
    arrives(&t.there.join("plan.md"), "save 9");
    wait(&t.a, "nothing to be left to send", |s| {
        let found = s.changes.checked.get(&t.web).map(|c| c.found.clone());
        s.changes.checking.is_none() && found == Some(Ok(Found::Same))
    });
    assert_eq!(t.ongoing(id).now, OnNow::Waiting);
    let said = t.printed(id);
    let more = &said[1..];
    assert!(more.iter().all(|l| l == "Pushed plan.md."), "{said:#?}");
}

#[test]
fn an_ordinary_pull_counts_what_it_removes_too() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(
        da.path(),
        db.path(),
        &[("plan.md", "first"), ("old.md", "x")],
    );
    std::fs::remove_file(t.there.join("old.md")).unwrap();
    t.transfer(Direction::Pull);
    wait(&t.a, "the entry of the pull", |s| {
        let last = s.arrivals.first();
        last.is_some_and(|a| a.asked && (a.files, a.removed) == (0, 1))
    });
    assert!(!t.here.join("old.md").exists());
}
