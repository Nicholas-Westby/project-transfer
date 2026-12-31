//! What a file has besides its text. A disk that can't keep every time, as
//! with FAT, HFS+ or exFAT, has it by another one than the other copy, and
//! both hold it all the same (`transfer::rounded`). Whether it runs as a
//! program is for whoever changed that last.

use crate::core_support::continuous::*;
use project_transfer::model::Direction;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

const FILES: [(&str, &str); 3] = [("plan.md", "one"), ("old.md", "old"), ("b.md", "b")];

/// Gives a file the time of `like` as such a disk would keep it.
fn rounded(path: &Path, like: &Path) {
    let at = std::fs::metadata(like).unwrap().modified().unwrap();
    let whole = at.duration_since(UNIX_EPOCH).unwrap().as_secs();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    let whole = UNIX_EPOCH + Duration::from_secs(whole);
    file.set_modified(whole).unwrap();
}

/// Someone lets a script run on the computer that gets it, while it is still
/// being written on the other one.
#[cfg(unix)]
#[test]
fn a_script_that_was_made_to_run_there_goes_on_running() {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    let give = |path: &Path, runs| {
        let mode = if runs { 0o755 } else { 0o644 };
        std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    };
    let runs = |path: &Path| path.metadata().unwrap().permissions().mode() & 0o111 != 0;
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), &FILES);
        let (from, to) = match way {
            Direction::Push => (&t.here, &t.there),
            Direction::Pull => (&t.there, &t.here),
        };
        let (ours, theirs) = (from.join("b.md"), to.join("b.md"));
        let another = |text: &str| {
            save(&from.join("plan.md"), text);
            arrives(&to.join("plan.md"), text);
        };
        let id = t.on(way);
        give(&theirs, true);
        another("two!");
        t.waits(id);
        assert!(runs(&theirs), "{way:?}: it was let run there");
        save(&ours, "later");
        arrives(&theirs, "later");
        assert!(runs(&theirs), "{way:?}: its text alone goes");
        // Once both are alike, what is changed of it here goes too.
        give(&ours, true);
        another("three!");
        t.waits(id);
        give(&ours, false);
        until("it to run there no more", || !runs(&theirs));
        let said = t.printed(id);
        assert!(!said.iter().any(|l| l.contains("changed on")), "{said:#?}");
    }
}

/// What became of it is known to be of the sending computer alone, also once
/// a pass moved something else.
#[test]
fn a_file_that_went_by_another_time_is_removed_with_its_copy() {
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), &FILES);
        let (from, to) = match way {
            Direction::Push => (&t.here, &t.there),
            Direction::Pull => (&t.there, &t.here),
        };
        for (name, _) in FILES {
            rounded(&to.join(name), &from.join(name));
        }
        let id = t.on(way);
        save(&from.join("plan.md"), "two!");
        arrives(&to.join("plan.md"), "two!");
        t.counts(id, 1);
        std::fs::remove_file(from.join("old.md")).unwrap();
        until("it to go there too", || !to.join("old.md").exists());
        save(&from.join("b.md"), "later");
        arrives(&to.join("b.md"), "later");
        let said = t.printed(id);
        assert!(!said.iter().any(|l| l.contains("changed on")), "{said:#?}");
    }
}
