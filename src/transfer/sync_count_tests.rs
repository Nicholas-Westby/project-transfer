use super::*;
use crate::manifest::Entry;
use crate::transfer::baseline::{Baseline, fingerprint};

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

/// What both computers held when their last transfer ended: these paths,
/// at these sizes and times.
fn held(files: &[(&str, u64, i64)]) -> Baseline {
    files
        .iter()
        .map(|&(rel, size, at)| fingerprint(rel, size, at))
        .collect()
}

fn tally(
    here: Option<&Manifest>,
    there: Option<&Manifest>,
    same: &[&str],
    both: Option<&Baseline>,
) -> Tally {
    let same: HashSet<String> = same.iter().map(|s| s.to_string()).collect();
    let mut t = Tally::default();
    let macs = (Os::MacOs, Os::MacOs);
    tally_folder(&mut t, here, there, &same, both, macs, None);
    t
}

#[test]
fn a_file_changed_on_both_sides_counts_for_the_later_one() {
    let here = folder(vec![file("a.txt", 3, 200), file("b.txt", 3, 100)]);
    let there = folder(vec![file("a.txt", 4, 100), file("b.txt", 4, 300)]);
    let t = tally(Some(&here), Some(&there), &[], None);
    assert_eq!((t.here, t.there), (1, 1));
    assert_eq!((t.newest_here, t.newest_there), (Some(200), Some(300)));
}

#[test]
fn a_new_time_on_the_same_content_does_not_count() {
    let here = folder(vec![file("a.txt", 3, 200)]);
    let there = folder(vec![file("a.txt", 3, 100)]);
    assert_eq!(
        tally(Some(&here), Some(&there), &["a.txt"], None),
        Tally::default()
    );
    // Without matching hashes it is a change.
    assert_eq!(tally(Some(&here), Some(&there), &[], None).here, 1);
}

#[test]
fn a_file_one_side_lacks_counts_for_the_side_that_has_it() {
    let here = folder(vec![file("new-here.txt", 1, 500)]);
    let there = folder(vec![file("new-there.txt", 1, 600)]);
    let t = tally(Some(&here), Some(&there), &[], None);
    assert_eq!((t.here, t.there), (1, 1));
    assert_eq!(t.newest_there, Some(600));
}

/// Both held kept.txt and old.txt when their last transfer ended; the other
/// side removed old.txt since, and this side added fresh.txt.
fn removed_there() -> (Manifest, Manifest, Baseline) {
    let here = folder(vec![
        file("kept.txt", 1, 900),
        file("old.txt", 1, 900),
        file("fresh.txt", 1, 1500),
    ]);
    let both = held(&[("kept.txt", 1, 900), ("old.txt", 1, 900)]);
    (here, folder(vec![file("kept.txt", 1, 900)]), both)
}

#[test]
fn a_file_both_held_that_one_side_lacks_was_removed_there() {
    let (here, there, both) = removed_there();
    let t = tally(Some(&here), Some(&there), &[], Some(&both));
    assert_eq!((t.here, t.there), (1, 1));
    // The removal has no time of its own.
    assert_eq!((t.newest_here, t.newest_there), (Some(1500), None));
    assert_eq!((t.removed_here, t.removed_there), (0, 1));
    let t = tally(Some(&there), Some(&here), &[], Some(&both));
    assert_eq!((t.here, t.there), (1, 1));
    assert_eq!((t.removed_here, t.removed_there), (1, 0));
}

#[test]
fn a_file_neither_held_counts_for_the_side_that_has_it_however_old() {
    // Unpacked there with the time it was packed at, long before.
    let here = folder(vec![file("notes.md", 5, 1000)]);
    let there = folder(vec![
        file("notes.md", 5, 1000),
        file("vendor/lib.py", 9, 10),
    ]);
    let both = held(&[("notes.md", 5, 1000)]);
    let t = tally(Some(&here), Some(&there), &[], Some(&both));
    assert_eq!((t.here, t.there, t.removed_here), (0, 1, 0));
}

#[test]
fn a_file_changed_on_one_side_counts_for_that_side_whatever_its_time() {
    // Rewritten there, yet with an older time than the copy both held.
    let mine = folder(vec![file("notes.md", 5, 1000)]);
    let theirs = folder(vec![file("notes.md", 14, 400)]);
    let both = held(&[("notes.md", 5, 1000)]);
    let t = tally(Some(&mine), Some(&theirs), &[], Some(&both));
    assert_eq!((t.here, t.there), (0, 1));
    assert_eq!(t.newest_there, Some(400));
    let t = tally(Some(&theirs), Some(&mine), &[], Some(&both));
    assert_eq!((t.here, t.there), (1, 0));
}

#[test]
fn a_file_changed_on_both_sides_since_the_last_transfer_counts_for_the_later_one() {
    let here = folder(vec![file("notes.md", 6, 2000)]);
    let there = folder(vec![file("notes.md", 7, 3000)]);
    let both = held(&[("notes.md", 5, 1000)]);
    let t = tally(Some(&here), Some(&there), &[], Some(&both));
    assert_eq!((t.here, t.there), (0, 1));
}

#[test]
fn without_a_baseline_no_file_counts_as_removed() {
    // old.txt may have been removed there or made here; nothing tells which.
    let (here, there, both) = removed_there();
    let t = tally(Some(&here), Some(&there), &[], None);
    assert_eq!((t.here, t.there), (2, 0));
    assert_eq!((t.removed_here, t.removed_there), (0, 0));
    // Both files only here may have been removed there.
    assert_eq!(t.unrecorded, 2);
    let t = tally(Some(&here), Some(&there), &[], Some(&both));
    assert_eq!(t.unrecorded, 0);
}

#[test]
fn a_copy_with_no_files_counts_as_missing() {
    let full = folder(vec![file("a.txt", 1, 10), file("b.txt", 1, 20)]);
    let empty = folder(vec![Entry {
        rel: "src".into(),
        kind: Kind::Dir,
    }]);
    let both = held(&[("a.txt", 1, 10), ("b.txt", 1, 20)]);
    let t = tally(Some(&empty), Some(&full), &[], Some(&both));
    assert_eq!((t.here, t.there), (0, 2));
    let t = tally(Some(&full), Some(&empty), &[], Some(&both));
    assert_eq!((t.here, t.there), (2, 0));
    // Without a baseline too: an empty copy is new, not unsure.
    let t = tally(Some(&full), Some(&empty), &[], None);
    assert_eq!((t.here, t.unrecorded), (2, 0));
}

#[test]
fn a_folder_missing_on_one_side_counts_every_file_for_the_other() {
    let here = folder(vec![file("a.txt", 1, 10), file("b.txt", 1, 20)]);
    let both = held(&[("a.txt", 1, 10), ("b.txt", 1, 20)]);
    let t = tally(Some(&here), None, &[], Some(&both));
    assert_eq!((t.here, t.there), (2, 0));
    let t = tally(None, Some(&here), &[], Some(&both));
    assert_eq!((t.here, t.there), (0, 2));
}

#[test]
fn folders_and_links_are_not_counted() {
    let dir = Entry {
        rel: "src".into(),
        kind: Kind::Dir,
    };
    let link = Entry {
        rel: "latest".into(),
        kind: Kind::Symlink {
            target: "v2".into(),
        },
    };
    let t = tally(
        Some(&folder(vec![dir, link])),
        Some(&folder(vec![])),
        &[],
        None,
    );
    assert_eq!(t, Tally::default());
}

#[test]
fn a_repository_counts_as_one_change_a_side() {
    // Three files edited here; one edited and committed there, which
    // rewrote the index and added four files under .git.
    let here = folder(vec![
        file("a.rs", 1, 300),
        file("b.rs", 1, 300),
        file("c.rs", 1, 300),
        file("d.rs", 1, 100),
        file(".git/index", 1, 100),
    ]);
    let there = folder(vec![
        file("a.rs", 2, 100),
        file("b.rs", 2, 100),
        file("c.rs", 2, 100),
        file("d.rs", 2, 400),
        file(".git/index", 2, 400),
        file(".git/COMMIT_EDITMSG", 1, 400),
        file(".git/logs/HEAD", 1, 400),
        file(".git/objects/ab/cdef", 1, 400),
        file(".git/objects/12/3456", 1, 400),
    ]);
    let t = tally(Some(&here), Some(&there), &[], None);
    assert_eq!((t.here, t.there), (3, 2));
    assert_eq!(t.newest_there, Some(400));
}

#[test]
fn a_copy_with_only_a_repository_counts_as_missing() {
    let fresh = folder(vec![file(".git/HEAD", 1, 5000)]);
    let full = folder(vec![file("a.txt", 1, 10), file("b.txt", 1, 20)]);
    let both = held(&[("a.txt", 1, 10), ("b.txt", 1, 20)]);
    let t = tally(Some(&fresh), Some(&full), &[], Some(&both));
    assert_eq!((t.here, t.there), (1, 2));
    assert_eq!(t.removed_here, 0);
}

#[test]
fn names_windows_cant_hold_count_for_neither_side_next_to_windows() {
    // A push to Windows skips them and a pull from it leaves them in place,
    // so they move neither way.
    let here = folder(vec![
        file("a.txt", 3, 100),
        file("CON.txt", 3, 100),
        file("notes/b?.txt", 3, 500),
    ]);
    let there = folder(vec![file("a.txt", 3, 100)]);
    let both = held(&[("a.txt", 3, 100), ("CON.txt", 3, 100)]);
    let mut t = Tally::default();
    let none = HashSet::new();
    tally_folder(
        &mut t,
        Some(&here),
        Some(&there),
        &none,
        Some(&both),
        (Os::MacOs, Os::Windows),
        None,
    );
    assert_eq!((t.here, t.there), (0, 0));
    // Between two Macs, CON.txt was removed there and b?.txt is new here.
    let t = tally(Some(&here), Some(&there), &[], Some(&both));
    assert_eq!((t.here, t.there, t.removed_there), (1, 1, 1));
}

/// An older version sent both to a Mac or to Windows, where the one it wrote
/// last is left, and wrote both down as held by both.
#[test]
fn a_name_the_other_disk_cant_hold_beside_another_wasnt_removed_there() {
    let two = folder(vec![file("README.md", 3, 100), file("readme.md", 5, 100)]);
    let one = folder(vec![file("README.md", 3, 100)]);
    let both = held(&[("README.md", 3, 100), ("readme.md", 5, 100)]);
    let count = |here, there, os| {
        let mut t = Tally::default();
        tally_folder(
            &mut t,
            Some(here),
            Some(there),
            &HashSet::new(),
            Some(&both),
            os,
            None,
        );
        (t.here, t.there, t.removed_here + t.removed_there)
    };
    for os in [Os::MacOs, Os::Windows] {
        assert_eq!(count(&two, &one, (Os::Linux, os)), (1, 0, 0), "{os:?}");
        assert_eq!(count(&one, &two, (os, Os::Linux)), (0, 1, 0), "{os:?}");
    }
    // A disk that has room for both lost one.
    let linux = (Os::Linux, Os::Linux);
    assert_eq!(count(&two, &one, linux), (0, 1, 1));
    assert_eq!(count(&one, &two, linux), (1, 0, 1));
}

#[test]
fn what_went_from_a_folder_with_a_like_one_beside_it_was_removed() {
    let paths = ["src/a.rs", "src/b.rs", "SRC/c.rs"];
    let both = held(&paths.map(|p| (p, 3, 100)));
    let dir = |rel: &str| Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    };
    let mut here = paths.map(|p| file(p, 3, 100)).to_vec();
    here.extend([dir("src"), dir("SRC")]);
    let there = folder(vec![dir("src"), file("src/a.rs", 3, 100)]);
    let t = tally(Some(&folder(here)), Some(&there), &[], Some(&both));
    // b.rs went, and c.rs never was there.
    assert_eq!((t.here, t.there, t.removed_there), (1, 1, 1));
}
