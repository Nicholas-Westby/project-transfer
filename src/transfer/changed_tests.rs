use super::*;
use crate::manifest::{Entry, Kind, Manifest};
use crate::model::Os;
use crate::transfer::baseline::{Baseline, fingerprint};
use crate::transfer::sync_count::{Tally, tally_folder};
use std::collections::HashSet;

fn file(rel: &str, size: u64, mtime_ms: i64) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size,
            mtime_ms,
            exec: false,
        },
    }
}

fn folder(entries: Vec<Entry>) -> Manifest {
    Manifest {
        entries,
        ..Default::default()
    }
}

fn held(files: &[(&str, u64, i64)]) -> Baseline {
    files
        .iter()
        .map(|&(rel, size, at)| fingerprint(rel, size, at))
        .collect()
}

/// Folder `app` counted with its paths listed, and the count.
fn listed(
    here: Option<&Manifest>,
    there: Option<&Manifest>,
    both: Option<&Baseline>,
) -> (Paths, Tally) {
    let mut t = Tally::default();
    let mut paths = Paths {
        folder: "app".into(),
        ..Default::default()
    };
    tally_folder(
        &mut t,
        here,
        there,
        &HashSet::new(),
        both,
        (Os::MacOs, Os::MacOs),
        Some(&mut paths),
    );
    paths.sort();
    (paths, t)
}

fn edits(added: &[&str], changed: &[&str], removed: &[&str]) -> Edits {
    let all = |l: &[&str]| l.iter().map(|p| p.to_string()).collect();
    Edits {
        added: all(added),
        changed: all(changed),
        removed: all(removed),
    }
}

#[test]
fn each_file_is_listed_for_the_side_that_changed_it() {
    let both = held(&[
        ("kept.txt", 1, 900),
        ("old.txt", 1, 900),
        ("edited.txt", 1, 900),
        ("gone.txt", 1, 900),
        ("both.txt", 1, 900),
    ]);
    let here = folder(vec![
        file("kept.txt", 1, 900),
        file("old.txt", 1, 900),
        file("edited.txt", 2, 1000),
        file("new.txt", 1, 1100),
        file("both.txt", 5, 1300),
    ]);
    let there = folder(vec![
        file("kept.txt", 1, 900),
        file("edited.txt", 1, 900),
        file("gone.txt", 1, 900),
        file("theirs.txt", 1, 1200),
        file("both.txt", 6, 1200),
    ]);
    let (paths, t) = listed(Some(&here), Some(&there), Some(&both));
    assert_eq!(
        paths.here,
        edits(
            &["app/new.txt"],
            &["app/both.txt", "app/edited.txt"],
            &["app/gone.txt"]
        )
    );
    assert_eq!(
        paths.there,
        edits(&["app/theirs.txt"], &[], &["app/old.txt"])
    );
    // Changed on both since the record: listed for the later copy, and here.
    assert_eq!(paths.on_both, ["app/both.txt"]);
    // The lists hold what the counts count.
    assert_eq!((t.here, t.there), (4, 2));
    assert_eq!((paths.here.count(), paths.there.count()), (4, 2));
}

#[test]
fn with_no_record_a_file_one_side_lacks_is_added_on_the_other_and_none_changed_on_both() {
    let here = folder(vec![file("a.txt", 1, 100), file("b.txt", 2, 300)]);
    let there = folder(vec![file("b.txt", 3, 200), file("c.txt", 1, 100)]);
    let (paths, t) = listed(Some(&here), Some(&there), None);
    assert_eq!(paths.here, edits(&["app/a.txt"], &["app/b.txt"], &[]));
    assert_eq!(paths.there, edits(&["app/c.txt"], &[], &[]));
    assert!(paths.on_both.is_empty(), "nothing says both changed it");
    assert_eq!(t.unrecorded, 2);
}

#[test]
fn a_repositorys_own_files_are_one_change_of_each_git_folder_they_are_in() {
    let here = folder(vec![
        file("README.md", 1, 100),
        file(".git/HEAD", 1, 500),
        file(".git/objects/ab/cd", 3, 500),
        file("lib/.git", 1, 100),
        file("lib/inner/.git/HEAD", 1, 700),
    ]);
    let there = folder(vec![
        file("README.md", 1, 100),
        file(".git/HEAD", 1, 100),
        file("lib/.git", 1, 100),
        file("lib/inner/.git/HEAD", 1, 600),
    ]);
    let (paths, t) = listed(Some(&here), Some(&there), None);
    assert_eq!(
        paths.here,
        edits(&[], &["app/.git", "app/lib/inner/.git"], &[])
    );
    assert_eq!(paths.there, Edits::default());
    // The count takes all of a folder's repository files as one change.
    assert_eq!(t.here, 1);
}

#[test]
fn a_project_only_one_computer_has_lists_all_its_files_as_added_there() {
    let here = folder(vec![file("a.txt", 1, 100), file("b/c.txt", 1, 100)]);
    let (paths, t) = listed(Some(&here), None, None);
    assert_eq!(paths.here, edits(&["app/a.txt", "app/b/c.txt"], &[], &[]));
    let (paths, _) = listed(None, Some(&here), None);
    assert_eq!(paths.there.added, ["app/a.txt", "app/b/c.txt"]);
    assert_eq!(
        t.unrecorded, 0,
        "with nothing there, nothing was removed there"
    );
}

#[test]
fn counting_without_a_list_lists_nothing_and_counts_the_same() {
    let here = folder(vec![file("a.txt", 1, 100)]);
    let there = folder(vec![file("b.txt", 1, 100)]);
    let mut t = Tally::default();
    tally_folder(
        &mut t,
        Some(&here),
        Some(&there),
        &HashSet::new(),
        None,
        (Os::MacOs, Os::MacOs),
        None,
    );
    let (_, listed_t) = listed(Some(&here), Some(&there), None);
    assert_eq!(t, listed_t);
}
