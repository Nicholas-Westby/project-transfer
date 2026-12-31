use super::*;
use crate::transfer::baseline::fingerprint;

fn file(rel: &str, size: u64, mtime_ms: i64) -> Entry {
    let kind = Kind::File {
        size,
        mtime_ms,
        exec: false,
    };
    Entry {
        rel: rel.into(),
        kind,
    }
}

fn listed(mut entries: Vec<Entry>) -> Manifest {
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    Manifest {
        entries,
        ..Default::default()
    }
}

/// So many files of a folder, each with a size and a time of its own.
fn files(folder: &str, numbers: std::ops::Range<u64>) -> Vec<Entry> {
    numbers
        .map(|n| file(&format!("{folder}/{n}.md"), 1000 + n, 5000 + n as i64))
        .collect()
}

fn held(m: &Manifest) -> Baseline {
    let of = |e: &Entry| stamp(e).map(|(size, at)| fingerprint(&e.rel, size, at));
    m.entries.iter().filter_map(of).collect()
}

fn at_first(from: &Manifest, to: &Manifest, both: &Baseline) -> bool {
    mostly(from, to, both, true)
}

/// The drive is off, its folder stays, and an editor saves into it what it
/// had open.
#[test]
fn a_file_that_is_there_again_alone_takes_no_other_away() {
    let to = listed(files("notes", 0..4));
    let both = held(&to);
    let saved = listed(vec![file("notes/1.md", 7, 9000)]);
    assert!(at_first(&saved, &to, &both));
    // With as many back as are gone, it reads as what its user did.
    let half = listed(files("notes", 0..2));
    assert!(!at_first(&half, &to, &both));
    assert!(!at_first(&to, &to, &both));
}

/// Its user works in it, and what goes is removed there too, as long as it
/// isn't nearly everything at once.
#[test]
fn later_only_many_at_once_are_held_back() {
    let few = listed(files("notes", 0..4));
    let one = listed(files("notes", 0..1));
    assert!(!mostly(&one, &few, &held(&few), false));
    let many = listed(files("notes", 0..100));
    let both = held(&many);
    let left = |n| listed(files("notes", 0..n));
    assert!(!mostly(&left(50), &many, &both, false));
    assert!(mostly(&left(49), &many, &both, false));
    let fewer = listed(files("notes", 0..60));
    assert!(!mostly(&left(10), &fewer, &both, false), "50 of them");
    assert!(mostly(&left(9), &fewer, &both, false));
}

#[test]
fn what_only_moved_is_not_gone() {
    let to = listed(files("notes", 0..100));
    let both = held(&to);
    let moved = listed(files("papers", 0..100));
    assert!(!at_first(&moved, &to, &both));
    // On a disk that rounds times it still has its name.
    let retimed = |e: Entry| match stamp(&e) {
        Some((size, _)) => file(&e.rel, size, 8000),
        None => e,
    };
    let rounded = files("papers", 0..100).into_iter().map(retimed).collect();
    assert!(!at_first(&listed(rounded), &to, &both));
    let renamed = (0..100).map(|n| file(&format!("day {n}.md"), 1000 + n, 5000 + n as i64));
    assert!(!at_first(&listed(renamed.collect()), &to, &both));
}

/// A single file that its user put another one in place of.
#[test]
fn one_file_goes_as_it_does_later() {
    let to = listed(files("notes", 0..1));
    let other = listed(files("ideas", 7..8));
    assert!(!at_first(&other, &to, &held(&to)));
}

/// Nothing takes them away: a pass removes what both held.
#[test]
fn files_that_only_the_other_computer_has_are_not_gone() {
    let both = listed(files("notes", 0..2));
    let more = files("notes", 0..2).into_iter().chain(files("own", 10..40));
    let to = listed(more.collect());
    let one = listed(files("notes", 0..1));
    assert!(!at_first(&one, &to, &held(&both)));
}
