//! What a pass says of the files that stay where they are.

use super::*;
use crate::transfer::check::Found;
use crate::transfer::{FolderPreview, Place, Summary};
use uuid::Uuid;

const WEB: FolderId = Uuid::from_u128(1);

fn listed(rel: &str, edit: Edit) -> Listed {
    Listed {
        folder: WEB,
        rel: rel.into(),
        edit,
    }
}

/// What a pass found and moved nothing of.
pub(in super::super) fn passed(here: Vec<Listed>, there: Vec<Listed>, both: Vec<Listed>) -> Passed {
    Passed {
        went: Vec::new(),
        summary: Summary::default(),
        left: Vec::new(),
        clashes: Vec::new(),
        left_more: false,
        unheld: Vec::new(),
        covers: Vec::new(),
        left_out: Vec::new(),
        away: false,
        found: Found::Same,
        listing: Listing {
            folders: vec![(WEB, "web".into())],
            here,
            there,
            both: both.into_iter().map(|l| (l, None)).collect(),
            ..Default::default()
        },
        in_part: false,
        gone: Vec::new(),
        there: None,
        looked: Default::default(),
        took: Default::default(),
    }
}

fn names(skipped: &[(&str, &str)], in_place: &[(&str, &str)]) -> FolderPreview {
    let all = |names: &[(&str, &str)]| -> Vec<(String, String)> {
        let names = names.iter();
        let each = names.map(|(rel, why)| (rel.to_string(), why.to_string()));
        each.collect()
    };
    FolderPreview {
        folder: WEB,
        name: "web".into(),
        skipped: all(skipped),
        left_in_place: all(in_place),
        ..Default::default()
    }
}

/// `path`, whether it should have gone, why it didn't.
fn told(p: &Passed) -> Vec<(&str, bool, &str)> {
    let all = p.unheld.iter();
    all.map(|u| (&*u.path, u.sent, &*u.why)).collect()
}

#[test]
fn a_name_that_cannot_go_is_none_that_both_changed() {
    let there = ["app.rs", "readme.md", "con/x.txt"].map(|rel| listed(rel, Edit::Added));
    let both = vec![listed("main.rs", Edit::Changed)];
    let mut p = passed(vec![], there.into(), both);
    let skipped = [
        ("readme.md", "It differs only by case."),
        ("a:b.txt", "It has a colon."),
        ("con", "It is reserved."),
        ("con/x.txt", "It is inside `con`."),
    ];
    let names = [names(&skipped, &[("a:b.txt", "It stays.")])];
    let names = Names::of(&names, &p.listing);
    left(&mut p, Direction::Pull, &[WEB], names);
    let clashes: Vec<&str> = p.clashes.iter().map(|l| &*l.rel).collect();
    assert_eq!(clashes, ["main.rs", "app.rs"]);
    assert_eq!(p.left, p.clashes);
    // Each with its reason, but none for what is in such a folder.
    let all = [
        ("a:b.txt", true, "It has a colon."),
        ("con", true, "It is reserved."),
        ("readme.md", true, "It differs only by case."),
    ];
    assert_eq!(told(&p), all);
}

/// It is tried again as a whole. Until then its files are none that somebody
/// changed on the receiving computer.
#[test]
fn what_is_in_a_folder_that_could_not_go_changed_on_no_other_computer() {
    let gone = ["lib/a.txt", "lib/sub/b.txt", "liberty.txt"];
    let gone = gone.map(|rel| listed(rel, Edit::Removed));
    let mut p = passed(gone.clone().into(), vec![], vec![]);
    p.summary.failures.push(Failure {
        folder: "web".into(),
        rel: "lib".into(),
        why: "It is open somewhere.".into(),
        place: Place::Peer,
        part_gone: true,
    });
    left(&mut p, Direction::Push, &[WEB], Names::default());
    assert_eq!(p.clashes, [gone[2].clone()]);
    assert_eq!(p.left, p.clashes);
}

/// A push from Windows leaves there what this computer can't hold. It is a
/// change of the other one, which can't come here either.
#[test]
fn one_that_cannot_come_back_is_not_said_to_be_able_to() {
    let there = ["extra.md", "readme.md"].map(|rel| listed(rel, Edit::Added));
    let mut p = passed(vec![], there.into(), vec![]);
    let in_place = [("readme.md", "Can't hold both."), ("a:b.txt", "A colon.")];
    // The other folder of the project is left out, and still counts.
    p.listing.folders.push((Uuid::from_u128(2), "docs".into()));
    let names = Names::of(&[names(&[], &in_place)], &p.listing);
    left(&mut p, Direction::Push, &[WEB], names);
    assert_eq!(p.left, [listed("extra.md", Edit::Added)]);
    assert!(p.clashes.is_empty());
    // Of the other name nobody has to hear: nothing says it changed.
    assert_eq!(told(&p), [("web/readme.md", false, "Can't hold both.")]);
}
