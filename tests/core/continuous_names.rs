//! Continuous pushes and pulls of files whose names change: moved, spelled
//! anew, or taken over by a folder.

use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::UiState;
use project_transfer::model::Direction;
use std::path::Path;

const FILES: [(&str, &str); 4] = [
    ("plan.md", "plan"),
    ("docs/a.md", "a"),
    ("docs/deep/b.md", "b"),
    ("notes", "a file yet"),
];

/// Every file under `root`, spelled as its disk has it, with its text.
fn all(root: &Path) -> Vec<String> {
    fn under(dir: &Path, start: &str, to: &mut Vec<String>) {
        for item in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = format!("{start}{}", item.file_name().to_string_lossy());
            match item.path().is_dir() {
                true => under(&item.path(), &format!("{name}/"), to),
                false => {
                    let text = std::fs::read_to_string(item.path()).unwrap_or_default();
                    to.push(format!("{name}: {text}"));
                }
            }
        }
    }
    let mut found = Vec::new();
    under(root, "", &mut found);
    found.sort();
    found
}

fn each_way(check: impl Fn(&Two, &Path, &Path)) {
    each_way_with(&FILES, check);
}

/// Where files are changed and where they arrive, with one on that goes
/// there.
pub fn each_way_with(files: &[(&str, &str)], check: impl Fn(&Two, &Path, &Path)) {
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = two(da.path(), db.path(), files);
        t.on(way);
        let (from, to) = match way {
            Direction::Push => (&t.here, &t.there),
            Direction::Pull => (&t.there, &t.here),
        };
        check(&t, from, to);
    }
}

fn alike(from: &Path, to: &Path) {
    let own = all(from);
    until(&format!("both to hold {own:#?}"), || all(to) == own);
}

#[test]
fn what_moves_is_moved_on_the_other_computer() {
    each_way(|_, from, to| {
        std::fs::rename(from.join("plan.md"), from.join("docs/plan.md")).unwrap();
        alike(from, to);
        std::fs::rename(from.join("docs"), from.join("papers")).unwrap();
        alike(from, to);
        // An empty folder is no file, but what was in it is gone from it.
        assert!(!to.join("docs/a.md").exists());
    });
}

/// On Windows and a Mac both names are one file, so the file must not go
/// with its old name.
#[test]
fn a_name_that_only_changes_its_case_keeps_its_file() {
    each_way(|t, from, to| {
        let lines = |s: &UiState| -> Vec<String> {
            let all = s.command_runs.values().flat_map(|r| r.lines.iter());
            all.map(|l| l.text.clone()).collect()
        };
        let told = |times| {
            wait(&t.a, "the pass to be told of", |s| {
                lines(s).iter().filter(|l| l.contains("Docs/a.md")).count() >= times
            });
        };
        std::fs::rename(from.join("plan.md"), from.join("Plan.md")).unwrap();
        alike(from, to);
        std::fs::rename(from.join("docs"), from.join("Docs")).unwrap();
        // The folder is named anew before its files are through, and what is
        // saved until then goes with them.
        told(1);
        alike(from, to);
        // It goes on by its new name.
        save(&from.join("Plan.md"), "planned");
        save(&from.join("Docs/a.md"), "aa");
        alike(from, to);
        // Nobody else touched a file, whatever became of its old name.
        told(2);
        let said = lines(&t.a.state());
        assert!(!said.iter().any(|l| l.contains("on both")), "{said:#?}");
    });
}

/// Windows would read it as a file in a folder, so it goes nowhere, not
/// between two Macs either.
#[cfg(unix)]
#[test]
fn a_name_that_cannot_go_is_told_of_once_with_why() {
    each_way(|t, from, to| {
        save(&from.join("one\\two.md"), "x");
        save(&from.join("plan.md"), "planned");
        arrives(&to.join("plan.md"), "planned");
        let id = t.a.state().continuous[0].command.unwrap();
        t.says(id, "one\\two.md: Its name contains a backslash");
        save(&from.join("plan.md"), "once more");
        arrives(&to.join("plan.md"), "once more");
        t.waits(id);
        let said = t.printed(id);
        let told = said.iter().filter(|l| l.contains("two.md")).count();
        assert_eq!(told, 1, "{said:#?}");
        assert_eq!(t.ongoing(id).left, 0, "{said:#?}");
        assert!(!to.join("one\\two.md").exists());
    });
}

#[test]
fn a_file_makes_room_for_a_folder_and_back() {
    each_way(|_, from, to| {
        std::fs::remove_file(from.join("notes")).unwrap();
        save(&from.join("notes/one.md"), "1");
        alike(from, to);
        std::fs::remove_dir_all(from.join("notes")).unwrap();
        save(&from.join("notes"), "a file again");
        alike(from, to);
    });
}
