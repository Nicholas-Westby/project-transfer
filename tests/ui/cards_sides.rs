//! The cards on a project's page while both computers have changes: what
//! each one's button takes, down to the description, and lists too long to
//! show whole.

use crate::cards::{asked, click, names};
use crate::ui_support::shots::home::listed;
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::model::Direction;
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::check::{Found, Side};
use project_transfer::transfer::listed::{Listed, Listing};
use std::sync::Arc;

/// `listed(0)`, with its list changed.
pub(crate) fn with_list(change: impl Fn(&mut Listing)) -> Arc<FakeBackend> {
    let fake = listed(0);
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        change(Arc::make_mut(&mut c.list));
        let Ok(Found::Newer(n)) = &mut c.found else {
            panic!("{:?}", c.found)
        };
        let twice = |side| c.list.counted_twice(side);
        n.here = c.list.here.len() as u64 + twice(Side::Here);
        n.there = c.list.there.len() as u64 + twice(Side::There);
    });
    fake
}

/// Whoever pushes one file mustn't bring back or replace what the other
/// computer did to hundreds.
#[test]
fn a_card_moves_what_it_lists_and_nothing_the_other_computer_changed() {
    let fake = with_list(|l| {
        l.both.clear();
        l.here.truncate(1);
        let one = l.there[0].clone();
        for n in 0..300 {
            let edit = [Edit::Added, Edit::Changed, Edit::Removed][n % 3];
            let rel = format!("moved/{n:03}.csv");
            l.there.push(Listed {
                rel,
                edit,
                ..one.clone()
            });
        }
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Push 1 change to Desktop Swift Heron");
    let (req, seen) = asked(&fake);
    let seen = seen.unwrap();
    assert!(req.only_chosen && !seen.review);
    assert_eq!(names(&seen), ["src/beds/layout.rs"]);
}

/// The same the other way round.
#[test]
fn a_pull_leaves_what_this_computer_changed() {
    let fake = with_list(|l| l.both.clear());
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Pull 2 changes from Desktop Swift Heron");
    let (req, seen) = asked(&fake);
    assert!(req.only_chosen && req.direction == Direction::Pull);
    assert_eq!(names(&seen.unwrap()).len(), 2);
}

/// The description was edited on `side` later.
fn edited(fake: &FakeBackend, side: Side) {
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        let Ok(Found::Newer(n)) = &mut c.found else {
            panic!("{:?}", c.found)
        };
        n.description = Some(side);
    });
}

/// It is a line of the card like any other, with a box of its own.
#[test]
fn the_description_goes_with_its_card_unless_unticked() {
    let fake = with_list(|l| l.here.truncate(1));
    edited(&fake, Side::Here);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Push 2 changes to Desktop Swift Heron");
    let (req, seen) = asked(&fake);
    let seen = seen.unwrap();
    assert!(req.only_chosen && seen.description && !seen.review);
    let fake = with_list(|l| l.here.truncate(1));
    edited(&fake, Side::Here);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Project description, changed");
    click(&mut h, "Push 1 change to Desktop Swift Heron");
    let seen = asked(&fake).1.unwrap();
    assert!(!seen.description && names(&seen) == ["src/beds/layout.rs"]);
}

/// Files that both changed used to turn this into a push of everything.
#[test]
fn a_description_alone_goes_alone() {
    let fake = with_list(|l| l.here.clear());
    edited(&fake, Side::Here);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Push description to Desktop Swift Heron");
    let (req, seen) = asked(&fake);
    let seen = seen.unwrap();
    assert!(req.only_chosen && seen.description && seen.files.is_empty());
    // Unticked, it leaves nothing to push.
    let fake = with_list(|l| l.here.clear());
    edited(&fake, Side::Here);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Project description, changed");
    click(&mut h, "Nothing ticked");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

/// Counted, but not all of them listed: the review ticks the rest too.
#[test]
fn a_list_cut_short_is_reviewed_with_what_it_left_out() {
    let fake = with_list(|l| {
        let one = l.there[0].clone();
        let file = |n: usize| Listed {
            rel: format!("moved/{n:03}.csv"),
            ..one.clone()
        };
        l.there = (0..500).map(file).collect();
        l.cut_there = true;
    });
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        if let Ok(Found::Newer(n)) = &mut c.found {
            n.there = 700;
        }
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Show the first 500");
    // This computer's own list has all there is, so it needs no review.
    h.get_by_label("Push 2 changes, delete 1 file on Desktop Swift Heron");
    h.get_by_label_contains("moved/000.csv, changed").click();
    h.run_ok();
    click(&mut h, "Review 699 changes…");
    let (req, seen) = asked(&fake);
    let seen = seen.unwrap();
    assert!(req.only_chosen && req.direction == Direction::Pull && seen.review);
    assert!(seen.cut && !seen.over);
    assert_eq!((seen.files.len(), seen.left.len()), (499, 1));
    assert_eq!(seen.left[0].rel, "moved/000.csv");
}
