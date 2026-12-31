//! Continuous pushes and pulls between two app cores on 127.0.0.1, driven
//! through actions as the window would: what one brings over, and what it
//! leaves alone.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, OnNow, RunStatus};
use project_transfer::model::Direction;
use project_transfer::transfer::check::Found;

#[test]
fn what_changes_here_goes_by_itself() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one"), ("old.md", "x")]);
    // Something waits already as it is turned on.
    save(&t.here.join("plan.md"), "two");
    let id = t.on(Direction::Push);
    assert_eq!(read(&t.there.join("plan.md")), "two");
    assert_eq!((t.ongoing(id).files, t.ongoing(id).passes), (1, 1));

    save(&t.here.join("plan.md"), "three!");
    arrives(&t.there.join("plan.md"), "three!");
    save(&t.here.join("notes/new.md"), "new");
    arrives(&t.there.join("notes/new.md"), "new");
    std::fs::remove_file(t.here.join("old.md")).unwrap();
    until("the removal to go", || !t.there.join("old.md").exists());
    t.waits(id);
    wait(&t.a, "all of it to be counted", |s| {
        s.ongoing(id).is_some_and(|o| o.files == 4)
    });
    let name = t.b_name();
    let said = t.printed(id);
    assert_eq!(said[0], "Pushed plan.md.");
    let gone = format!("Removed old.md on {name}.");
    assert!(said.contains(&"Pushed notes/new.md.".into()), "{said:#?}");
    assert!(said.contains(&gone), "{said:#?}");
    let s = t.a.state();
    let run = &s.command_runs[&id];
    assert_eq!(run.status, RunStatus::Running);
    let passes = s.ongoing(id).unwrap().passes;
    let how = run.state.clone().unwrap();
    assert_eq!(
        (how.words, how.look),
        (format!("On · {passes} pushes"), false)
    );
    assert!(run.clock.read().is_some());
    // The page knows that nothing waits, without a check of its own.
    let found = s.changes.checked.get(&t.web).map(|c| c.found.clone());
    assert_eq!(found, Some(Ok(Found::Same)));
}

#[test]
fn what_changes_there_comes_by_itself() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one"), ("old.md", "x")]);
    let id = t.on(Direction::Pull);
    save(&t.there.join("plan.md"), "theirs");
    arrives(&t.here.join("plan.md"), "theirs");
    save(&t.there.join("notes/new.md"), "new");
    arrives(&t.here.join("notes/new.md"), "new");
    std::fs::remove_file(t.there.join("old.md")).unwrap();
    until("the removal to come", || !t.here.join("old.md").exists());
    wait(&t.a, "all of it to be counted", |s| {
        s.ongoing(id).is_some_and(|o| o.files == 3)
    });
    let said = t.printed(id);
    assert!(said.contains(&"Pulled plan.md.".into()), "{said:#?}");
    assert!(said.contains(&"Removed old.md here.".into()), "{said:#?}");
    // What changed here alone stays, and is none that it brings back.
    save(&t.here.join("plan.md"), "mine now");
    save(&t.there.join("other.md"), "o");
    arrives(&t.here.join("other.md"), "o");
    assert_eq!(read(&t.here.join("plan.md")), "mine now");
    assert_eq!(read(&t.there.join("plan.md")), "theirs");
}

#[test]
fn what_the_receiving_computer_changed_stays_on_both() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let files = [
        ("theirs.md", "1"),
        ("both.md", "2"),
        ("gone.md", "3"),
        ("mine.md", "4"),
    ];
    let t = two(da.path(), db.path(), &files);
    let id = t.on(Direction::Push);
    save(&t.there.join("theirs.md"), "changed there");
    save(&t.there.join("both.md"), "changed there");
    save(&t.there.join("extra.md"), "added there");
    std::fs::remove_file(t.there.join("gone.md")).unwrap();
    save(&t.here.join("both.md"), "changed here too");
    save(&t.here.join("mine.md"), "changed here");
    arrives(&t.there.join("mine.md"), "changed here");
    t.says(id, "both.md changed on both computers");
    let name = t.b.state().me.name.clone();
    t.says(id, &format!("gone.md was removed on {name}, so it"));
    assert_eq!(read(&t.there.join("theirs.md")), "changed there");
    assert_eq!(read(&t.there.join("both.md")), "changed there");
    assert_eq!(read(&t.there.join("extra.md")), "added there");
    assert!(!t.there.join("gone.md").exists());
    assert_eq!(read(&t.here.join("both.md")), "changed here too");
    wait(&t.a, "what is left alone to be counted", |s| {
        s.ongoing(id)
            .is_some_and(|o| o.left == 4 && o.needs_a_look())
    });
    // It is there on the page, to be looked at.
    let s = t.a.state();
    let list = s.changes.checked[&t.web].list.clone();
    drop(s);
    assert_eq!((list.there.len(), list.both.len()), (3, 1), "{list:?}");
    // Said once, however often it looks.
    save(&t.here.join("mine.md"), "again and again");
    arrives(&t.there.join("mine.md"), "again and again");
    t.waits(id);
    let said = t.printed(id);
    let clashes = said.iter().filter(|l| l.contains("both.md")).count();
    assert_eq!(clashes, 1, "{said:#?}");

    // Its user puts it right by hand, and it goes on with the file.
    save(&t.here.join("both.md"), "changed there");
    save(&t.here.join("mine.md"), "once more");
    arrives(&t.there.join("mine.md"), "once more");
    save(&t.here.join("both.md"), "and on");
    arrives(&t.there.join("both.md"), "and on");
}

#[test]
fn files_it_leaves_out_never_go_and_wake_nothing() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    t.a.act(Action::SetIgnores {
        extra: vec!["build/".into()],
        conditional: Vec::new(),
        always_include: Vec::new(),
        removed_defaults: Vec::new(),
    });
    let id = t.on(Direction::Push);
    save(&t.here.join("build/out.bin"), "made");
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
    assert!(!t.there.join("build").exists());
    // A rule that its user takes away while it is on counts from then on.
    t.a.act(Action::SetIgnores {
        extra: Vec::new(),
        conditional: Vec::new(),
        always_include: Vec::new(),
        removed_defaults: Vec::new(),
    });
    arrives(&t.there.join("build/out.bin"), "made");
    assert_eq!(t.ongoing(id).left, 0);
}

#[test]
fn both_ways_at_once_settle() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let push = t.on(Direction::Push);
    let pull = t.on(Direction::Pull);
    save(&t.here.join("plan.md"), "from here");
    arrives(&t.there.join("plan.md"), "from here");
    save(&t.there.join("plan.md"), "from there");
    arrives(&t.here.join("plan.md"), "from there");
    save(&t.here.join("plan.md"), "from here again");
    arrives(&t.there.join("plan.md"), "from here again");
    wait(&t.a, "each to have moved its own", |s| {
        s.ongoing(push).is_some_and(|o| o.files == 2 && o.left == 0)
            && s.ongoing(pull).is_some_and(|o| o.files == 1 && o.left == 0)
    });
    // Nothing goes back and forth.
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!((t.ongoing(push).files, t.ongoing(pull).files), (2, 1));
    assert_eq!(t.ongoing(push).now, OnNow::Waiting);
}
