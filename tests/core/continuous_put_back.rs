//! A large folder goes on the other computer, and its user puts it back here
//! while it still does. Nothing says how far that computer got as the
//! connection broke or Stop was chosen, and what is missing there then is no
//! change of its user's.

use crate::continuous_lets_go::{FILES, Going, count, going};
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::Action;
use project_transfer::model::Direction;
use std::time::Duration;

/// `lib` is on its way out of B's copy.
fn removed(all: &[Direction]) -> Going {
    going(all)
}

fn put_back(g: &Going) {
    let (bin, lib) = (g.t.here.with_file_name("lib"), g.t.here.join("lib"));
    until("the folder to be put back", || {
        std::fs::rename(&bin, &lib).is_ok()
    });
}

/// All of it is on both, and stays there.
fn is_whole(g: &Going) {
    until("all of it to be there again", || count(&g.lib) == FILES);
    // Longer than from one look at both copies to the next.
    std::thread::sleep(Duration::from_secs(3));
    let both = [&g.lib, &g.t.here.join("lib")].map(|lib| count(lib));
    assert_eq!(both, [FILES; 2]);
}

#[test]
fn it_comes_back_there_once_the_connection_is_back() {
    let g = removed(&[Direction::Push]);
    g.t.door.close();
    put_back(&g);
    g.t.door.open();
    is_whole(&g);
}

/// A pull takes what is missing there for what its user there removed.
#[test]
fn a_pull_beside_it_takes_none_of_it_away_here() {
    let g = removed(&[Direction::Push, Direction::Pull]);
    g.t.door.close();
    put_back(&g);
    g.t.door.open();
    is_whole(&g);
}

#[test]
fn nor_does_one_that_goes_on_after_stop() {
    let g = removed(&[Direction::Push, Direction::Pull]);
    g.t.a.act(Action::StopCommand(g.id));
    put_back(&g);
    g.t.over(g.id);
    until("a look of the pull", || {
        g.t.a.settle();
        g.t.a.state().continuous.len() == 1
    });
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(count(&g.t.here.join("lib")), FILES);
    g.t.run(g.id);
    is_whole(&g);
}

/// A file went there as the connection broke, and nobody here heard of that
/// before the next look. Then its user there takes it out of the recycle bin,
/// as it was.
#[test]
fn what_its_user_there_puts_back_stays() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let files = ["plan.md", "old.md", "b.md", "c.md"].map(|name| (name, "one"));
    let t = two(da.path(), db.path(), &files);
    let id = t.on(Direction::Push);
    let there = t.there.join("old.md");
    let at = there.metadata().unwrap().modified().unwrap();
    t.door.answers_late(400);
    std::fs::remove_file(t.here.join("old.md")).unwrap();
    until("it to go there", || !there.exists());
    t.door.close();
    t.door.answers_late(0);
    t.door.open();
    t.says(id, "Removed old.md");
    t.settles(id);
    save(&there, "one");
    let file = std::fs::File::options().write(true).open(&there).unwrap();
    file.set_modified(at).unwrap();
    drop(file);
    // Each has the next look find it there.
    for text in ["two", "three"] {
        save(&t.here.join("plan.md"), text);
        arrives(&t.there.join("plan.md"), text);
        t.settles(id);
    }
    assert!(there.exists(), "{:#?}", t.printed(id));
}

/// Nobody put it back. What went by the first push nobody has told of yet.
#[test]
fn a_folder_that_goes_by_two_pushes_is_told_whole() {
    let g = removed(&[Direction::Push]);
    g.t.door.close();
    std::thread::sleep(Duration::from_millis(300));
    g.t.door.open();
    until("the rest to go", || !g.lib.exists());
    g.t.says(g.id, "Removed lib/ (1,500 files) on ");
    g.t.counts(g.id, FILES as u64);
    wait(&g.t.b, "the other computer to count the same", |s| {
        s.continuous
            .first()
            .is_some_and(|o| o.files == FILES as u64)
    });
}
