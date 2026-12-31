use super::super::Shelf;
use super::*;
use crate::manifest::{Entry, Kind};
use std::fs;
use std::time::{Duration, Instant};

/// A data home. What came into it is removed by a thread of its own, which
/// has to be done before the home goes, or a part of it would stay.
struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Home {
        Home(tempfile::tempdir().unwrap())
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let files = self.path().join("scratchpad-files");
        let left = || fs::read_dir(&files).is_ok_and(|mut all| all.next().is_some());
        let by = Instant::now() + Duration::from_secs(10);
        while left() && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A folder `beds` with a file in it that came from another computer.
fn came(home: &Path) -> Vec<Attached> {
    let kind = Kind::File {
        size: 4,
        mtime_ms: 0,
        exec: false,
    };
    let items = [("beds", Kind::Dir), ("beds/mint.txt", kind)].map(|(rel, kind)| Entry {
        rel: rel.into(),
        kind,
    });
    let kept = Shelf::open(home).room(&items).unwrap();
    fs::write(kept.path.join("beds/mint.txt"), "mint").unwrap();
    kept.attached(&items)
}

#[test]
fn what_came_is_kept_for_every_note_that_names_it() {
    let home = Home::new();
    let all = came(home.path());
    let known = Known::of(&[], &all);
    let beds = &all[0].path;
    // With what it came to, which a folder of this computer doesn't say.
    assert_eq!(known.look(beds).unwrap(), all[0]);
    // A part of it, however it is written.
    for at in [beds.join("mint.txt"), beds.join("../beds/mint.txt")] {
        let part = known.look(&at).unwrap();
        assert_eq!((part.name.as_str(), part.bytes), ("mint.txt", Some(4)));
        assert_eq!(part.kept, all[0].kept, "{}", at.display());
    }
}

#[cfg(unix)]
#[test]
fn a_link_to_what_came_keeps_it_too() {
    let home = Home::new();
    let all = came(home.path());
    let link = home.path().join("link");
    std::os::unix::fs::symlink(all[0].path.join("mint.txt"), &link).unwrap();
    let found = Known::of(&[], &all).look(&link).unwrap();
    assert_eq!(found.kept, all[0].kept);
}

#[test]
fn a_file_of_this_computer_is_looked_at_again_unless_the_note_has_it() {
    let home = Home::new();
    let plan = home.path().join("plan.txt");
    fs::write(&plan, "mint").unwrap();
    let old = [Attached::look(&plan).unwrap()];
    fs::write(&plan, "mint and peas").unwrap();
    let all = came(home.path());
    let every = || old.iter().chain(&all);
    let now = Known::of(&[], every()).look(&plan).unwrap();
    assert_eq!((now.bytes, now.kept), (Some(13), None));
    // As it stands in the note, also once it is gone.
    fs::remove_file(&plan).unwrap();
    assert_eq!(Known::of(&old, every()).look(&plan).unwrap(), old[0]);
    assert!(Known::of(&[], every()).look(&plan).is_err());
}
