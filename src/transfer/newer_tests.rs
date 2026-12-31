use super::*;
use crate::ignore_rules::IgnoreSpec;
use crate::manifest::compare;
use crate::transfer::baseline::{fingerprint, prints_of};

pub(super) fn file(rel: &str, size: u64, mtime_ms: i64) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size,
            mtime_ms,
            exec: false,
        },
    }
}

pub(super) fn dir(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    }
}

pub(super) fn man(mut entries: Vec<Entry>) -> Manifest {
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    Manifest {
        entries,
        ..Default::default()
    }
}

/// What both held: each of `files` as it was then.
pub(super) fn held(files: &[Entry]) -> Baseline {
    files.iter().flat_map(prints_of).collect()
}

pub(super) fn newer(src: &Manifest, dst: &Manifest, both: Option<&Baseline>) -> Vec<String> {
    let read = Read {
        dst,
        both,
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    find(&compare(src, dst), &read).newer.into_iter().collect()
}

pub(super) fn unproven(src: &Manifest, dst: &Manifest, both: Option<&Baseline>) -> Vec<String> {
    let read = Read {
        dst,
        both,
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    let found = find(&compare(src, dst), &read);
    found.unproven.into_iter().collect()
}

#[test]
fn without_a_record_only_a_later_time_counts() {
    // The copy here is older than the one replacing it there, and the
    // other way round; a file only the receiving side has may be new or
    // left over, which nothing tells apart.
    let src = man(vec![file("a.md", 1, 100), file("b.md", 1, 300)]);
    let dst = man(vec![
        file("a.md", 2, 200),
        file("b.md", 2, 200),
        file("c.md", 1, 900),
    ]);
    assert_eq!(newer(&src, &dst, None), ["a.md"]);
}

#[test]
fn the_record_says_which_side_changed_a_file_whatever_the_times() {
    let was = [
        file("mine.md", 1, 100),
        file("theirs.md", 1, 100),
        file("gone.md", 1, 100),
    ];
    // Changed here at a time older than the other side's: the other side's
    // copy is still the one both held, so it changed nothing.
    let src = man(vec![
        file("mine.md", 2, 50),
        file("theirs.md", 1, 100),
        file("both.md", 3, 400),
    ]);
    // Changed there at an older time, which still makes it newer there.
    let dst = man(vec![
        file("mine.md", 1, 100),
        file("theirs.md", 2, 90),
        file("both.md", 4, 300),
        file("gone.md", 1, 100),
        file("new.md", 1, 10),
    ]);
    let both = held(&was);
    // both.md changed on both sides, and the copy here is later; gone.md
    // was removed here, and new.md added there since.
    assert_eq!(newer(&src, &dst, Some(&both)), ["new.md", "theirs.md"]);
}

#[test]
fn a_folder_counts_when_anything_inside_changed_there() {
    let was = [file("old/a.md", 1, 100), file("kept/a.md", 1, 100)];
    let src = man(vec![]);
    let dst = man(vec![
        dir("old"),
        file("old/a.md", 1, 100),
        file("old/b.md", 1, 200),
        dir("kept"),
        file("kept/a.md", 1, 100),
        // Sorts between `kept` and `kept/`, outside the folder.
        file("kept.md", 1, 300),
    ]);
    let both = held(&was);
    assert_eq!(newer(&src, &dst, Some(&both)), ["kept.md", "old"]);
}

/// Whoever made it a program, or no program any more, did so since both held
/// it, and what the other one did to its text goes without that.
#[test]
fn a_program_is_what_the_computer_that_changed_it_says() {
    let run = |size, exec| Entry {
        rel: ".git/hooks/pre-commit".into(),
        kind: Kind::File {
            size,
            mtime_ms: 1,
            exec,
        },
    };
    let look = |was: Option<bool>, src: Entry, dst: Entry| {
        let (src, dst) = (man(vec![src]), man(vec![dst]));
        let both = was.map(|exec| held(&[run(1, exec)]));
        let read = Read {
            dst: &dst,
            both: both.as_ref(),
            own: None,
            usual: None,
            dest_os: Os::Linux,
        };
        let found = find(&compare(&src, &dst), &read);
        assert!(found.unproven.is_empty() || both.is_none());
        (found.newer.len(), found.own_bit.len())
    };
    for bit in [true, false] {
        let (as_it_was, other) = (run(1, bit), run(1, !bit));
        // By the receiving computer, and by the sending one.
        assert_eq!(look(Some(bit), as_it_was.clone(), other.clone()), (1, 1));
        assert_eq!(look(Some(!bit), as_it_was.clone(), other.clone()), (0, 0));
        // With other text from the sending one.
        assert_eq!(look(Some(bit), run(2, bit), other.clone()), (0, 1));
        assert_eq!(look(Some(!bit), run(2, bit), other.clone()), (0, 0));
        assert_eq!(look(None, run(2, bit), other), (0, 0), "nothing tells");
        assert_eq!(look(Some(bit), run(2, bit), as_it_was), (0, 0));
    }
}

#[test]
fn adding_a_file_or_fixing_a_time_loses_nothing() {
    let src = man(vec![file("new.md", 1, 900)]);
    let dst = man(vec![file("same.md", 1, 200)]);
    let both = held(&[]);
    let mut plan = compare(&src, &man(vec![]));
    // Same content: only the time is set.
    plan.changes
        .push(Change::TimestampOnly(file("same.md", 1, 100)));
    let read = Read {
        dst: &dst,
        both: Some(&both),
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    assert!(find(&plan, &read).newer.is_empty());
}

#[test]
fn a_repository_s_own_files_never_count() {
    let src = man(vec![file(".git/index", 1, 100)]);
    let dst = man(vec![
        file(".git/index", 2, 200),
        file(".git/ORIG_HEAD", 1, 1),
    ]);
    assert!(newer(&src, &dst, Some(&held(&[]))).is_empty());
    assert!(newer(&src, &dst, None).is_empty());
}

#[test]
fn what_the_usual_list_leaves_out_has_no_record() {
    // "Send everything" moves node_modules, which no baseline holds: being
    // missing from it says nothing, so only the times speak.
    let src = man(vec![file("node_modules/x.js", 1, 300)]);
    let dst = man(vec![
        file("node_modules/x.js", 2, 200),
        file("node_modules/y.js", 1, 1),
    ]);
    let usual = Matcher::new(&IgnoreSpec {
        patterns: vec!["node_modules/".into()],
        ..Default::default()
    })
    .unwrap();
    let both = held(&[]);
    let read = Read {
        dst: &dst,
        both: Some(&both),
        own: None,
        usual: Some(&usual),
        dest_os: Os::Windows,
    };
    assert!(find(&compare(&src, &dst), &read).newer.is_empty());
}

#[test]
fn what_both_held_is_kept_for_every_file_a_change_touches() {
    let was = [
        file("a.md", 1, 100),
        file("old/b.md", 1, 100),
        file("c.md", 1, 100),
    ];
    let src = man(vec![file("a.md", 2, 200), file("c.md", 1, 100)]);
    let dst = man(vec![
        file("a.md", 1, 100),
        dir("old"),
        file("old/b.md", 1, 100),
        file("c.md", 1, 100),
    ]);
    let both = held(&was);
    let read = Read {
        dst: &dst,
        both: Some(&both),
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    let mut before = find(&compare(&src, &dst), &read).before;
    before.sort();
    // c.md is unchanged, so no change touches it.
    let fp = |rel: &str| (rel.to_string(), fingerprint(rel, 1, 100));
    assert_eq!(before, [fp("a.md"), fp("old/b.md")]);
}

/// A name spelled in another case is an added one where the disk has one
/// name for both, with no line for the old spelling.
#[test]
fn what_both_held_is_kept_under_the_line_that_spells_it_anew() {
    let was = [file("Docs/a.md", 1, 100)];
    let src = man(vec![dir("docs"), file("docs/a.md", 1, 100)]);
    let dst = man(vec![dir("Docs"), file("Docs/a.md", 1, 100)]);
    let mut plan = compare(&src, &dst);
    plan.changes.retain(|c| matches!(c, Change::Add(_)));
    let both = held(&was);
    let read = Read {
        dst: &dst,
        both: Some(&both),
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    let old = fingerprint("Docs/a.md", 1, 100);
    assert_eq!(find(&plan, &read).before, [("docs/a.md".to_string(), old)]);
}
