//! What a pass that broke off had on its way, as the look after it reads the
//! record.

use super::{by, folder, manifest, on_record, places, prints};
use crate::manifest::Manifest;
use crate::model::{Baselines, Direction};
use crate::transfer::baseline::Baseline;
use crate::transfer::continuous::kept::{Copies, Kept, Record};
use crate::transfer::records::OnRecord;
use std::collections::HashSet;

/// `old.md` was on its way out there as a pass broke off.
fn broke_off() -> Baselines {
    let gone = prints(&[("old.md", 3, 30)]);
    Baselines {
        underway: [(folder(), [Vec::new(), gone])].into(),
        ..on_record(&[("plan.md", 4, 100)])
    }
}

fn look_there(own: OnRecord, there: Option<&Manifest>) -> (Baseline, Record) {
    let here = manifest(&[("plan.md", 4, 100)]);
    let mut record = Record::default();
    let copies = Copies {
        here: Some(&here),
        there,
        same: &HashSet::new(),
        direction: Direction::Push,
        differ: true,
        places: places("garden"),
    };
    let both = Kept::default().settle(folder(), own, &copies, &mut record);
    (both.unwrap(), record)
}

/// Its user there can put it back as it was, and that is a change of theirs.
#[test]
fn what_was_under_way_is_settled_once() {
    let own = broke_off();
    let (went, goes) = (
        manifest(&[("plan.md", 4, 100)]),
        manifest(&[("plan.md", 4, 100), ("old.md", 3, 30)]),
    );
    for (there, held) in [(&went, false), (&goes, true)] {
        let (both, record) = look_there(by(&own, Some(there)), Some(there));
        assert_eq!(both.holds("old.md", 3, 30), held);
        // Neither says more of it than what was on record, and it has to go
        // off that all the same.
        let news = record.news().unwrap();
        assert_eq!(news.folders[&folder()].len(), 1 + usize::from(held));
        assert!(news.underway.is_empty());
    }
}

/// Neither an unplugged drive nor an empty folder in its place tells what
/// went.
#[test]
fn what_was_under_way_waits_until_the_folder_is_there() {
    let own = broke_off();
    let none = manifest(&[]);
    for there in [None, Some(&none)] {
        let (both, record) = look_there(by(&own, there), there);
        assert!(!both.holds("old.md", 3, 30));
        assert!(record.news().is_none());
        // As it goes on record with the pass that brings the others.
        let held = record.held();
        assert_eq!(held.folders, own.folders);
        assert_eq!(held.places, own.places);
        assert_eq!(held.underway, own.underway);
    }
}

/// It works out what was under way anew each time it is asked.
#[test]
fn what_only_the_other_computer_has_on_record_is_taken_down_here() {
    let there = manifest(&[("plan.md", 4, 100)]);
    let told = OnRecord {
        both: Some(prints(&[("plan.md", 4, 100)]).into_iter().collect()),
        own: None,
    };
    let (_, record) = look_there(told, Some(&there));
    assert_eq!(record.news().unwrap().folders[&folder()].len(), 1);
}
