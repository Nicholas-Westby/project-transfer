use super::*;
use crate::manifest::Entry;

/// A folder holding `files`, each as (path, size, time).
fn folder(files: &[(&str, u64, i64)]) -> Manifest {
    let mut entries: Vec<Entry> = files
        .iter()
        .map(|&(rel, size, mtime_ms)| Entry {
            rel: rel.into(),
            kind: Kind::File {
                size,
                mtime_ms,
                exec: false,
            },
        })
        .collect();
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    Manifest {
        entries,
        ..Default::default()
    }
}

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| p.to_string()).collect()
}

fn hashes(mine: &[(&str, &str)], theirs: &[(&str, &str)]) -> Hashes {
    let map = |l: &[(&str, &str)]| {
        l.iter()
            .map(|(r, h)| (r.to_string(), h.to_string()))
            .collect()
    };
    (map(mine), map(theirs))
}

#[test]
fn a_file_is_hashed_once_while_neither_copy_changes() {
    let id = FolderId::from_u128(1);
    let here = folder(&[("a.txt", 5, 100), ("b.txt", 5, 100)]);
    let there = folder(&[("a.txt", 5, 200), ("b.txt", 5, 200)]);
    let needs = paths(&["a.txt", "b.txt"]);
    let mut known = Known::default();
    let (same, ask) = known.recall(id, &needs, &here, &there);
    assert!(same.is_empty());
    assert_eq!(ask, needs);

    let found = hashes(
        &[("a.txt", "x"), ("b.txt", "y")],
        &[("a.txt", "x"), ("b.txt", "z")],
    );
    known.keep(id, &needs, &found, &here, &there);
    let (same, ask) = known.recall(id, &needs, &here, &there);
    assert_eq!(same, HashSet::from(["a.txt".to_string()]));
    assert!(ask.is_empty(), "{ask:?}");

    // Touched again here: only that file is hashed again.
    let touched = folder(&[("a.txt", 5, 300), ("b.txt", 5, 100)]);
    let (same, ask) = known.recall(id, &needs, &touched, &there);
    assert!(same.is_empty());
    assert_eq!(ask, paths(&["a.txt"]));
}

#[test]
fn what_hashing_could_not_answer_is_asked_again() {
    let id = FolderId::from_u128(1);
    let here = folder(&[("a.txt", 5, 100)]);
    let there = folder(&[("a.txt", 5, 200)]);
    let needs = paths(&["a.txt"]);
    let mut known = Known::default();
    // The copy there couldn't be read.
    known.keep(id, &needs, &hashes(&[("a.txt", "x")], &[]), &here, &there);
    assert_eq!(known.recall(id, &needs, &here, &there).1, needs);
}

#[test]
fn files_that_no_longer_differ_in_time_are_forgotten() {
    let id = FolderId::from_u128(1);
    let here = folder(&[("a.txt", 5, 100), ("b.txt", 5, 100)]);
    let there = folder(&[("a.txt", 5, 200), ("b.txt", 5, 200)]);
    let mut known = Known::default();
    let both = paths(&["a.txt", "b.txt"]);
    let found = hashes(
        &[("a.txt", "x"), ("b.txt", "y")],
        &[("a.txt", "x"), ("b.txt", "y")],
    );
    known.keep(id, &both, &found, &here, &there);
    // A transfer gave b.txt the same time on both: only a.txt still needs
    // an answer, which a check that hashed nothing keeps.
    let a = paths(&["a.txt"]);
    known.keep(id, &a, &Hashes::default(), &here, &there);
    assert_eq!(known.folders[&id].len(), 1);
    let (same, ask) = known.recall(id, &a, &here, &there);
    assert_eq!((same.len(), ask.len()), (1, 0));
    // And with nothing left to answer, the folder is dropped.
    known.keep(id, &[], &Hashes::default(), &here, &there);
    assert!(known.folders.is_empty());
}
