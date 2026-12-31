//! A project's folder that isn't there for a while, as the drive it is on was
//! unplugged, while a continuous push or pull is on.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use project_transfer::core::Action;
use project_transfer::model::Direction;
use std::path::Path;

const FILES: [(&str, &str); 3] = [("plan.md", "one"), ("b.md", "b"), ("notes/a.md", "a")];

fn as_they_were(dir: &Path) {
    for (name, text) in FILES {
        assert_eq!(read(&dir.join(name)), text, "{name}");
    }
}

/// An editor saves what it had open into the empty folder that some systems
/// keep where a drive shows. Everything else is still on that drive.
#[test]
fn a_file_saved_where_the_drive_was_takes_no_other_away() {
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), &FILES);
        let (from, to, home) = match way {
            Direction::Push => (&t.here, &t.there, &da),
            Direction::Pull => (&t.there, &t.here, &db),
        };
        let id = t.on(way);
        let drive = home.path().join("drive");
        std::fs::rename(from, &drive).unwrap();
        std::fs::create_dir(from).unwrap();
        t.says(id, "Left out garden: It has no files on ");
        save(&from.join("plan.md"), "saved");
        t.says(
            id,
            "Left out garden: More than half of its files are gone from ",
        );
        as_they_were(to);
        std::fs::remove_dir_all(from).unwrap();
        std::fs::rename(&drive, from).unwrap();
        save(&from.join("b.md"), "later");
        arrives(&to.join("b.md"), "later");
        assert_eq!(read(&to.join("plan.md")), "one");
        assert_eq!(read(&to.join("notes/a.md")), "a");
    }
}

/// The same where nobody looked meanwhile, as it was off.
#[test]
fn nor_does_one_that_is_there_as_it_is_turned_on_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &FILES);
    let id = t.on(Direction::Push);
    t.a.act(Action::StopCommand(id));
    t.over(id);
    std::fs::remove_dir_all(&t.here).unwrap();
    save(&t.here.join("plan.md"), "saved");
    t.run(id);
    t.says(
        id,
        "Left out garden: More than half of its files are gone from ",
    );
    as_they_were(&t.there);
}

/// Chosen by mistake, or as a new place for files that are yet to be moved
/// there. Nothing on record is about that one.
#[test]
fn another_folder_in_its_place_takes_nothing_away() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &FILES);
    let id = t.on(Direction::Push);
    let other = da.path().join("other");
    save(&other.join("own.md"), "own");
    let folder = t.a.state().project(t.web).unwrap().folders[0].id;
    let is_at = |path: &Path| t.a.act(Action::SetFolderPath(t.web, folder, path.into()));
    is_at(&other);
    t.says(
        id,
        "Left out garden: The two copies differ, and nothing tells which computer changed what",
    );
    as_they_were(&t.there);
    assert!(!t.there.join("own.md").exists());
    is_at(&t.here);
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
}

/// So quickly that no look finds the place empty. The look before had all of
/// the files, but in the folder that was there then.
#[test]
fn another_folder_put_in_its_place_at_once_takes_nothing_away() {
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), &FILES);
        let (from, to, home) = match way {
            Direction::Push => (&t.here, &t.there, &da),
            Direction::Pull => (&t.there, &t.here, &db),
        };
        let id = t.on(way);
        t.settles(id);
        let (other, old) = (home.path().join("other"), home.path().join("old"));
        save(&other.join("new.md"), "new");
        std::fs::rename(from, &old).unwrap();
        std::fs::rename(&other, from).unwrap();
        t.says(
            id,
            "Left out garden: More than half of its files are gone from ",
        );
        as_they_were(to);
        assert!(!to.join("new.md").exists());
        std::fs::rename(from, &other).unwrap();
        std::fs::rename(&old, from).unwrap();
        save(&from.join("plan.md"), "later");
        arrives(&to.join("plan.md"), "later");
        assert_eq!(read(&to.join("notes/a.md")), "a");
    }
}

/// Its user moves the folder with all that is in it, and says so.
#[test]
fn a_folder_that_moved_with_its_files_goes_on_from_its_new_place() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &FILES);
    t.on(Direction::Push);
    let moved = da.path().join("elsewhere");
    std::fs::rename(&t.here, &moved).unwrap();
    let folder = t.a.state().project(t.web).unwrap().folders[0].id;
    t.a.act(Action::SetFolderPath(t.web, folder, moved.clone()));
    // It is on record there once a look found the two alike.
    let records = t.a.logs_dir().with_file_name("baselines");
    let record = records.join(format!("{}/{}.json", t.web, t.b_id));
    until("the look at its new place", || {
        read(&record).contains("elsewhere")
    });
    save(&moved.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
    std::fs::remove_file(moved.join("b.md")).unwrap();
    until("the removal to go", || !t.there.join("b.md").exists());
    assert_eq!(read(&t.there.join("notes/a.md")), "a");
}

/// What was saved meanwhile goes without another change, and is still known
/// to have changed here alone.
#[test]
fn a_push_goes_on_once_the_folder_there_is_back() {
    // Some systems keep an empty folder where a drive shows.
    for keeps_a_folder in [false, true] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), &FILES);
        let id = t.on(Direction::Push);
        let drive = db.path().join("drive");
        std::fs::rename(&t.there, &drive).unwrap();
        if keeps_a_folder {
            std::fs::create_dir(&t.there).unwrap();
        }
        save(&t.here.join("plan.md"), "two");
        t.says(id, "Left out garden: ");
        if keeps_a_folder {
            // Fails if anything went into it.
            std::fs::remove_dir(&t.there).unwrap();
        }
        std::fs::rename(&drive, &t.there).unwrap();
        arrives(&t.there.join("plan.md"), "two");
        t.counts(id, 1);
        let mut said = t.printed(id);
        let last = said.split_off(said.len() - 2);
        assert_eq!(last, ["garden is no longer left out.", "Pushed plan.md."]);
        // Said once more where a look came between the empty folder's end and
        // the drive.
        let away = |l: &String| l.starts_with("Left out garden: ");
        assert!(said[1..].iter().all(away), "{said:#?}");
    }
}
