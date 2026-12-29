//! A name added where the disk has another spelling of it, which a preview
//! treats as a change of that file.

use super::super::tests::{dir, file, held, man};
use super::super::{Baseline, Found, Read, find};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Entry, Manifest, compare};
use crate::model::Os;
use crate::transfer::baseline::fingerprint;
use crate::transfer::drop_unholdable;
use std::collections::BTreeSet;
use std::slice::from_ref;

/// What a transfer from `src`, on Linux, into `dst` on `os` finds, with the
/// record that both share.
fn found(src: &[Entry], dst: &[Entry], both: Option<&[Entry]>, os: Os) -> Found {
    let (src, dst) = (man(src.to_vec()), man(dst.to_vec()));
    let both: Option<Baseline> = both.map(held);
    let ignore = Matcher::new(&IgnoreSpec::default()).unwrap();
    let plan = drop_unholdable(compare(&src, &dst), &src, &dst, Os::Linux, os, &ignore).plan;
    find(&plan, &read(&dst, both.as_ref(), os))
}

fn read<'a>(dst: &'a Manifest, both: Option<&'a Baseline>, dest_os: Os) -> Read<'a> {
    Read {
        dst,
        both,
        own: None,
        usual: None,
        dest_os,
    }
}

fn set(rels: &[&str]) -> BTreeSet<String> {
    rels.iter().map(|r| r.to_string()).collect()
}

/// `README.md` here and `readme.md` there: which of them is newer, whether
/// the one there may be the only copy, and which one goes.
#[test]
fn another_spelling_counts_as_a_change_of_the_file_it_replaces() {
    let (new, old) = ("README.md", "readme.md");
    let was = [file(old, 1, 100)];
    let both = Some(&was[..]);
    for (what, here, there, both, newer, unproven) in [
        // Only the name changed here, or the text too: nothing is lost.
        (
            "renamed here",
            file(new, 1, 100),
            file(old, 1, 100),
            both,
            false,
            false,
        ),
        (
            "rewritten here",
            file(new, 2, 300),
            file(old, 1, 100),
            both,
            false,
            false,
        ),
        // Edited there since, whatever the times say.
        (
            "edited there",
            file(new, 1, 100),
            file(old, 3, 50),
            both,
            true,
            true,
        ),
        // Changed on both: the later one is the newer.
        (
            "both, later there",
            file(new, 2, 300),
            file(old, 3, 400),
            both,
            true,
            true,
        ),
        (
            "both, later here",
            file(new, 2, 300),
            file(old, 3, 200),
            both,
            false,
            true,
        ),
        // With no record only the times tell, and nothing shows that this
        // computer had what is there, unless it is the very same file.
        (
            "new, later there",
            file(new, 2, 300),
            file(old, 3, 400),
            None,
            true,
            true,
        ),
        (
            "new, later here",
            file(new, 2, 300),
            file(old, 3, 200),
            None,
            false,
            true,
        ),
        (
            "new and the same",
            file(new, 2, 300),
            file(old, 2, 300),
            None,
            false,
            false,
        ),
    ] {
        for os in [Os::Windows, Os::MacOs] {
            let f = found(from_ref(&here), from_ref(&there), both, os);
            assert_eq!(f.newer.contains(new), newer, "{what}: newer");
            assert_eq!(f.unproven.contains(new), unproven, "{what}: unproven");
            assert_eq!(f.over.get(new).map(String::as_str), Some(old), "{what}");
        }
        // Linux keeps the two apart.
        let f = found(&[here], &[there], None, Os::Linux);
        assert!(f.over.is_empty() && !f.newer.contains(new) && !f.unproven.contains(new));
    }
}

/// The other way round: the name changed there, which is a change of that
/// computer's too, and this one may still have written the file.
#[test]
fn a_file_renamed_there_stays_unless_this_one_changed_later() {
    let was = [file("readme.md", 1, 100)];
    let there = |size, at| [file("README.md", size, at)];
    let of = |here: Entry, there: &[Entry]| found(&[here], there, Some(&was), Os::Windows);
    let same = file("readme.md", 1, 100);
    for there in [there(1, 100), there(3, 50)] {
        assert_eq!(of(same.clone(), &there).newer, set(&["readme.md"]));
    }
    let f = of(file("readme.md", 2, 300), &there(1, 100));
    assert_eq!((f.newer, f.unproven), (set(&[]), set(&["readme.md"])));
}

/// A line that is left out keeps what both held before, so that the next
/// transfer still tells whose change it was.
#[test]
fn what_both_held_is_kept_by_either_name() {
    let was = [file("readme.md", 1, 100)];
    let print = |of: &str| super::super::super::baseline::fingerprint(of, 1, 100);
    let kept = |here: Entry, there: Entry| found(&[here], &[there], Some(&was), Os::Windows).before;
    let one = |new: &str| vec![(new.to_string(), print("readme.md"))];
    // Renamed here, and edited there or not.
    for there in [file("readme.md", 3, 400), file("readme.md", 1, 100)] {
        assert_eq!(kept(file("README.md", 1, 100), there), one("README.md"));
    }
    // Renamed there.
    let same = file("readme.md", 1, 100);
    assert_eq!(kept(same, file("README.md", 1, 100)), one("readme.md"));
}

/// Files in a folder that only changes its case are held each to its own.
#[test]
fn each_file_of_a_folder_in_other_case_goes_or_stays_by_itself() {
    let was = [file("docs/a.md", 1, 100), file("docs/b.md", 1, 100)];
    let here = [
        dir("Docs"),
        file("Docs/a.md", 1, 100),
        file("Docs/b.md", 1, 100),
    ];
    let there = [
        dir("docs"),
        file("docs/a.md", 1, 100),
        file("docs/b.md", 2, 200),
    ];
    let f = found(&here, &there, Some(&was), Os::Windows);
    assert_eq!(f.newer, set(&["Docs/b.md"]));
    assert_eq!(f.over.get("Docs/a.md").unwrap(), "docs/a.md");
    assert!(!f.over.contains_key("Docs"));
}

/// Only a Mac's disk takes these for one: the line of the new spelling says
/// all there is to say of the file, once.
#[test]
fn on_a_mac_another_spelling_of_an_accent_is_a_change_of_the_same_file() {
    let (new, old) = ("Caf\u{e9}.md", "Cafe\u{301}.md");
    let was = [file(old, 1, 100)];
    let print = fingerprint(old, 1, 100);
    for (here, there, both, newer) in [
        (file(new, 1, 100), file(old, 3, 200), Some(&was[..]), true),
        // Changed on both, later here.
        (file(new, 2, 300), file(old, 3, 200), Some(&was[..]), false),
        (file(new, 2, 300), file(old, 3, 400), None, true),
        (file(new, 2, 300), file(old, 3, 200), None, false),
    ] {
        let f = found(&[here], &[there], both, Os::MacOs);
        let left = if newer { &[new][..] } else { &[] };
        assert_eq!((f.newer, f.unproven), (set(left), set(&[new])));
        assert_eq!(f.over, [(new.to_string(), old.to_string())].into());
        // Left out, it stays the other computer's change, by the new name.
        let kept = both.filter(|_| newer).map(|_| (new.to_string(), print));
        assert_eq!(f.before, kept.into_iter().collect::<Vec<_>>());
    }
}

/// A repository's own files make sense only together, so no line of them
/// is unticked by itself or says more than that they go.
#[test]
fn a_repository_s_own_files_go_together() {
    let (new, old) = (".git/refs/heads/Beds", ".git/refs/heads/beds");
    let f = found(
        &[file(new, 1, 100)],
        &[file(old, 2, 200)],
        None,
        Os::Windows,
    );
    assert!(f.newer.is_empty() && f.over.is_empty());
    assert_eq!(f.unproven, set(&[new]));
}
