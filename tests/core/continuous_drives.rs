//! A project of two folders, one of them on a drive that is unplugged for a
//! while, on either computer. The other folder goes on, and what changed in
//! the first goes once its drive is back, still known to be one computer's
//! change.

use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, ContinuousPace, OnNow};
use project_transfer::model::Direction;
use std::path::PathBuf;

const FILES: [(&str, &str); 2] = [("plan.md", "one"), ("b.md", "b")];

/// `garden`, which has `files`, and `photos` on both, alike since one push,
/// and where each has the second one.
pub fn with_photos(
    da: &tempfile::TempDir,
    db: &tempfile::TempDir,
    files: &[(&str, &str)],
    pace: ContinuousPace,
) -> (Two, [PathBuf; 2]) {
    let t = paired_with(da.path(), db.path(), files, pace);
    let here = da.path().join("src/photos");
    for name in ["a.txt", "b.txt", "c.txt"] {
        save(&here.join(name), name);
    }
    t.a.act(Action::AddFolder(t.web, here.clone()));
    t.a.settle();
    t.transfer(Direction::Push);
    // Two folders stand beside each other in one of the project's own.
    let s = t.b.state();
    let at = |name: &str| {
        let folders = &s.project(t.web).unwrap().folders;
        let f = folders.iter().find(|f| f.name == name).unwrap();
        f.local_path.clone().unwrap()
    };
    let (garden, there) = (at("garden"), at("photos"));
    drop(s);
    (Two { there: garden, ..t }, [here, there])
}

/// The drive is this computer's if `ours`.
fn goes_on(way: Direction, ours: bool) {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (t, photos) = with_photos(&da, &db, &FILES, quick());
    let [here, there] = &photos;
    let (from, to, photos_from, photos_to) = match way {
        Direction::Push => (&t.here, &t.there, here, there),
        Direction::Pull => (&t.there, &t.here, there, here),
    };
    let id = t.on(way);
    let (folder, home) = if ours { (here, &da) } else { (there, &db) };
    let drive = home.path().join("drive");
    std::fs::rename(folder, &drive).unwrap();
    save(&from.join("plan.md"), "two");
    arrives(&to.join("plan.md"), "two");
    let whose = if ours {
        "this computer".into()
    } else {
        t.b_name()
    };
    let why = format!("Left out photos: It isn't where it was on {whose} any more. Connect the ");
    t.says(id, &why);
    wait(&t.a, "it to stand in its row", |s| {
        s.ongoing(id).is_some_and(|o| o.now == OnNow::Away)
    });
    let away = folder == photos_from;
    let changed = if away { &drive } else { photos_from };
    save(&changed.join("a.txt"), "changed meanwhile");
    // This one leaves a record of both folders too.
    save(&from.join("plan.md"), "three");
    arrives(&to.join("plan.md"), "three");
    assert!(!folder.exists(), "nothing is made in its place");
    std::fs::rename(&drive, folder).unwrap();
    arrives(&photos_to.join("a.txt"), "changed meanwhile");
    t.waits(id);
    // Each file is named with its folder, also while the other one was away.
    let said = t.printed(id);
    let plan = |l: &&String| l.contains("plan.md") && !l.contains("garden/plan.md");
    assert_eq!(said.iter().find(plan), None, "{said:#?}");
}

/// The second folder of a project is replaced by another one at once, and
/// the first one goes on beside it.
#[test]
fn another_folder_in_place_of_the_second_one_takes_nothing_away() {
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (t, [here, there]) = with_photos(&da, &db, &FILES, quick());
        let (from, to, photos_from, photos_to, home) = match way {
            Direction::Push => (&t.here, &t.there, &here, &there, &da),
            Direction::Pull => (&t.there, &t.here, &there, &here, &db),
        };
        let id = t.on(way);
        t.settles(id);
        let other = home.path().join("other");
        save(&other.join("new.txt"), "new");
        std::fs::rename(photos_from, home.path().join("old")).unwrap();
        std::fs::rename(&other, photos_from).unwrap();
        t.says(
            id,
            "Left out photos: More than half of its files are gone from ",
        );
        for name in ["a.txt", "b.txt", "c.txt"] {
            assert!(photos_to.join(name).exists(), "{name}");
        }
        save(&from.join("plan.md"), "two");
        arrives(&to.join("plan.md"), "two");
    }
}

#[test]
fn a_folder_that_is_away_here_goes_on_once_it_is_back() {
    goes_on(Direction::Push, true);
    goes_on(Direction::Pull, true);
}

#[test]
fn one_that_is_away_there_does_too() {
    goes_on(Direction::Push, false);
    goes_on(Direction::Pull, false);
}
