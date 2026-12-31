use super::gone::Gone;
use super::kept::{Copies, Kept, Record};
use crate::manifest::{Entry, Kind, Manifest, Reads};
use crate::model::{Baselines, Direction, FolderId};
use crate::transfer::baseline::{Baseline, fingerprint};
use crate::transfer::records::{OnRecord, Whose, held};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[path = "under_way_tests.rs"]
mod under_way;

pub(super) fn manifest(files: &[(&str, u64, i64)]) -> Manifest {
    let mut entries: Vec<Entry> = files
        .iter()
        .map(|(rel, size, mtime_ms)| Entry {
            rel: (*rel).into(),
            kind: Kind::File {
                size: *size,
                mtime_ms: *mtime_ms,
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

fn prints(files: &[(&str, u64, i64)]) -> Vec<u64> {
    let print = |(rel, size, at): &(&str, u64, i64)| fingerprint(rel, *size, *at);
    files.iter().map(print).collect()
}

/// This computer's own record, by which both held these files.
fn on_record(both: &[(&str, u64, i64)]) -> Baselines {
    Baselines {
        folders: [(folder(), prints(both))].into(),
        places: [(folder(), places("garden"))].into(),
        ..Baselines::none(Uuid::nil())
    }
}

/// What a look goes by that has `own`, and finds `there` on the other
/// computer.
fn by<'a>(own: &'a Baselines, there: Option<&Manifest>) -> OnRecord<'a> {
    let there = there.cloned().unwrap_or_default();
    OnRecord {
        both: held(own, folder(), &there, Whose::Theirs),
        own: Some(own),
    }
}

/// What a look for a push makes of `both`, with these copies.
pub(super) fn settled(
    kept: &Kept,
    both: &[(&str, u64, i64)],
    here: &Manifest,
    there: &Manifest,
    same: &[&str],
) -> (Baseline, Record) {
    let mut record = Record::default();
    let same: HashSet<String> = same.iter().map(|s| (*s).to_owned()).collect();
    let copies = Copies {
        here: Some(here),
        there: Some(there),
        same: &same,
        direction: Direction::Push,
        differ: true,
        places: places("garden"),
    };
    let own = on_record(both);
    let now = kept.settle(folder(), by(&own, Some(there)), &copies, &mut record);
    (now.unwrap(), record)
}

pub(super) fn folder() -> FolderId {
    Uuid::from_u128(7)
}

fn places(here: &str) -> [String; 2] {
    [here.into(), "there".into()]
}

/// How many entries `record` has of the folder.
fn count(record: &Record) -> usize {
    record.settled(Uuid::nil()).folders[&folder()].len()
}

#[test]
fn a_file_that_is_alike_on_both_was_held_by_both_whoever_brought_it() {
    let alike = manifest(&[("plan.md", 4, 100)]);
    let (both, _) = settled(&Kept::default(), &[], &alike, &alike, &[]);
    // One of them changes it next, and it is known to be that one alone.
    assert!(both.holds("plan.md", 4, 100));
}

#[test]
fn what_neither_has_any_more_is_forgotten() {
    let here = manifest(&[("plan.md", 5, 300), ("a.txt", 1, 10)]);
    let there = manifest(&[("plan.md", 4, 200), ("a.txt", 1, 10)]);
    let held = [("plan.md", 4, 200), ("plan.md", 3, 100), ("a.txt", 1, 10)];
    let (both, record) = settled(&Kept::default(), &held, &here, &there, &[]);
    assert!(both.holds("plan.md", 4, 200) && both.holds("a.txt", 1, 10));
    // Its own computer changed it, so the next look has to know the last
    // one and not every one before: an old copy put back is a change.
    assert!(!both.holds("plan.md", 3, 100));
    assert!(!both.holds("plan.md", 5, 300));
    assert_eq!(count(&record), 2);
    // Also the last one, for whose place a new one may come.
    let none = manifest(&[]);
    let (both, _) = settled(&Kept::default(), &held, &none, &none, &[]);
    assert_eq!(both, Baseline::default());
}

/// It takes with it what it would tell, until it is back.
#[test]
fn nothing_is_forgotten_while_a_copy_is_not_there() {
    let here = manifest(&[("plan.md", 5, 300), ("a.txt", 1, 10)]);
    let held = [("plan.md", 4, 200), ("a.txt", 1, 10), ("a.txt", 1, 12)];
    let mut record = Record::default();
    let copies = Copies {
        here: Some(&here),
        there: None,
        same: &HashSet::new(),
        direction: Direction::Push,
        differ: false,
        places: places("garden"),
    };
    let own = on_record(&held);
    let kept = Kept::default();
    let gone = kept.settle(folder(), by(&own, None), &copies, &mut record);
    let none = manifest(&[]);
    let (emptied, other) = settled(&kept, &held, &here, &none, &[]);
    let (emptied_here, _) = settled(&kept, &held, &none, &here, &[]);
    for both in [gone.unwrap(), emptied, emptied_here] {
        for (rel, size, at) in held {
            assert!(both.holds(rel, size, at), "{rel} {at}");
        }
        assert!(!both.holds("plan.md", 5, 300));
    }
    assert_eq!((count(&record), count(&other)), (3, 3));
    assert!(record.news().is_none() && other.news().is_none());
}

#[test]
fn the_same_content_under_two_times_was_held_by_both() {
    let here = manifest(&[("plan.md", 4, 300)]);
    let there = manifest(&[("plan.md", 4, 200)]);
    let (both, _) = settled(&Kept::default(), &[], &here, &there, &["plan.md"]);
    assert!(both.holds("plan.md", 4, 300) && both.holds("plan.md", 4, 200));
    let (both, _) = settled(&Kept::default(), &[], &here, &there, &[]);
    assert!(!both.holds("plan.md", 4, 300) && !both.holds("plan.md", 4, 200));
}

/// As where someone put the second one in place by hand.
#[test]
fn two_copies_that_are_alike_need_no_record_and_two_others_do() {
    let (one, other) = (
        manifest(&[("plan.md", 4, 100)]),
        manifest(&[("plan.md", 5, 200)]),
    );
    let look = |own: Option<Baselines>, there, differ| {
        let mut record = Record::default();
        let copies = Copies {
            here: Some(&one),
            there: Some(there),
            same: &HashSet::new(),
            direction: Direction::Push,
            differ,
            places: places("garden"),
        };
        let none = OnRecord {
            both: None,
            own: None,
        };
        let on_record = own.as_ref().map_or(none, |own| by(own, Some(there)));
        let now = Kept::default().settle(folder(), on_record, &copies, &mut record);
        (now, record)
    };
    let (alike, record) = look(None, &one, false);
    assert!(alike.unwrap().holds("plan.md", 4, 100));
    let news = record.news().unwrap();
    assert_eq!(news.folders[&folder()].len(), 1);
    assert_eq!(news.places[&folder()], places("garden"));
    // It is on record from then on, and nothing is written each time.
    let alike = Some(on_record(&[("plan.md", 4, 100)]));
    let (_, record) = look(alike.clone(), &one, false);
    assert!(record.knows(folder()) && record.news().is_none());
    let (_, record) = look(alike, &other, true);
    assert!(record.differs && record.news().is_none());
    // Nothing tells which of the two is the newer one.
    let (none, record) = look(None, &other, true);
    assert_eq!(none, None);
    assert!(!record.knows(folder()) && record.news().is_none());
}

/// What both have by now, whoever brought it there.
#[test]
fn a_look_that_finds_more_than_is_on_record_has_news() {
    let held = [("plan.md", 4, 100)];
    let both = manifest(&[("plan.md", 4, 100), ("a.txt", 1, 10)]);
    let (_, record) = settled(&Kept::default(), &held, &both, &both, &[]);
    assert_eq!(record.news().unwrap().folders[&folder()].len(), 2);
}

#[test]
fn a_folder_that_holds_no_file_any_more_is_told_apart() {
    let (none, some) = (manifest(&[]), manifest(&[("plan.md", 4, 100)]));
    let held = [("plan.md", 4, 100)];
    let (_, record) = settled(&Kept::default(), &held, &none, &some, &[]);
    assert_eq!(record.gone[&folder()], Gone::All);
    // Git's own files are none of the project's.
    let git = manifest(&[(".git/HEAD", 4, 100)]);
    let (_, record) = settled(&Kept::default(), &held, &git, &some, &[]);
    assert_eq!(record.gone[&folder()], Gone::All);
    let (_, record) = settled(&Kept::default(), &held, &some, &none, &[]);
    assert_eq!(record.gone[&folder()], Gone::There);
    // It waits for its first files, and none went from it.
    let (_, record) = settled(&Kept::default(), &[], &some, &none, &[]);
    assert!(record.gone.is_empty());
}

/// Its user removes two of three files. What did it is known only from one
/// look to the next, and only where the folder stays where it is and is the
/// same one: another in its place never had them.
#[test]
fn most_of_a_folders_files_go_only_where_the_look_before_had_them() {
    let held = [("a.md", 1, 10), ("b.md", 2, 20), ("c.md", 3, 30)];
    let of = |files, number| Manifest {
        number,
        ..manifest(files)
    };
    let (all, one) = (of(&held, Some((1, 1))), of(&held[..1], Some((1, 1))));
    let look = |kept: &Kept, here: &Manifest, reads, place| {
        let mut record = Record::default();
        record.reads = reads;
        let copies = Copies {
            here: Some(here),
            there: Some(&all),
            same: &HashSet::new(),
            direction: Direction::Push,
            differ: true,
            places: places(place),
        };
        let own = on_record(&held);
        kept.settle(folder(), by(&own, Some(&all)), &copies, &mut record);
        record
    };
    let gone = |kept: &Kept, reads, place| look(kept, &one, reads, place).gone;
    let most = HashMap::from([(folder(), Gone::Most)]);
    let mut kept = Kept::default();
    assert_eq!(gone(&kept, Reads::Lists, "garden"), most);
    kept.learned(&look(&kept, &all, Reads::Files, "garden"));
    assert!(gone(&kept, Reads::Lists, "garden").is_empty());
    assert_eq!(gone(&kept, Reads::Lists, "other"), most);
    for number in [Some((1, 2)), None] {
        let another = of(&held[..1], number);
        let found = look(&kept, &another, Reads::Lists, "garden");
        assert_eq!(found.gone, most, "{number:?}");
    }
    // The look before broke off, or it was off until now.
    assert_eq!(gone(&kept, Reads::Files, "garden"), most);
    // Such a look is none that had them.
    kept.learned(&look(&kept, &one, Reads::Files, "garden"));
    assert_eq!(gone(&kept, Reads::Lists, "garden"), most);
    // An older version on the computer they come from has no number for it.
    let (all, one) = (of(&held, None), of(&held[..1], None));
    kept.learned(&look(&kept, &all, Reads::Files, "garden"));
    let found = look(&kept, &one, Reads::Lists, "garden");
    assert!(found.gone.is_empty());
}
