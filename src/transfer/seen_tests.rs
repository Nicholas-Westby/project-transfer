use super::*;
use crate::manifest::{Entry, Plan};
use crate::transfer::preview::tests::preview;
use uuid::Uuid;

fn file(rel: &str) -> Entry {
    let kind = Kind::File {
        size: 1,
        mtime_ms: 1,
        exec: false,
    };
    Entry {
        rel: rel.into(),
        kind,
    }
}

fn of(rel: &str, kind: Kind) -> Entry {
    Entry {
        rel: rel.into(),
        kind,
    }
}

fn update(rel: &str) -> Change {
    Change::Update {
        entry: file(rel),
        dest_newer: false,
    }
}

fn plan(changes: Vec<Change>) -> Preview {
    let mut p = preview(vec![Plan {
        changes,
        needs_hash: vec![],
    }]);
    p.folders[0].dest_set_up = true;
    p
}

fn seen(files: &[(&str, Edit)]) -> Seen {
    let listed = files.iter().map(|(rel, edit)| Listed {
        folder: Uuid::nil(),
        rel: rel.to_string(),
        edit: *edit,
    });
    Seen {
        files: listed.collect(),
        description: false,
        review: false,
    }
}

#[test]
fn it_goes_ahead_only_with_what_was_listed() {
    let list = seen(&[
        ("a.rs", Edit::Changed),
        ("new/b.rs", Edit::Added),
        ("c.rs", Edit::Removed),
    ]);
    let same = || {
        vec![
            Change::Add(of("new", Kind::Dir)),
            Change::Add(file("new/b.rs")),
            update("a.rs"),
            Change::TimestampOnly(file("t.rs")),
            Change::RemoveFile("c.rs".into()),
        ]
    };
    assert!(list.covers(&plan(same())));
    for more in [
        update("d.rs"),
        Change::Add(file("d.rs")),
        Change::Add(of("l", Kind::Symlink { target: "x".into() })),
        Change::RemoveFile("d.rs".into()),
        Change::Replace { entry: file("d") },
    ] {
        let mut changes = same();
        changes.push(more.clone());
        assert!(!list.covers(&plan(changes)), "{more:?} was not listed");
    }
    let fewer = same().into_iter().skip(3).collect();
    assert!(!list.covers(&plan(fewer)), "the button promised three");
    // Listed as changed, it is now one to remove.
    let turned = vec![Change::RemoveFile("a.rs".into())];
    assert!(!seen(&[("a.rs", Edit::Changed)]).covers(&plan(turned)));
}

/// Listed as one change, a repository that is gone would take every commit
/// along.
#[test]
fn a_repository_that_goes_is_always_shown() {
    let list = seen(&[("sub/.git", Edit::Changed)]);
    assert!(list.covers(&plan(vec![update("sub/.git/HEAD")])));
    let rel = || "sub/.git".to_string();
    for gone in [
        Change::RemoveDir {
            rel: rel(),
            files: 9,
            ignored: 0,
        },
        Change::RemoveFile(rel()),
        Change::Replace {
            entry: file("sub/.git"),
        },
    ] {
        assert!(!list.covers(&plan(vec![gone.clone()])), "{gone:?}");
    }
}

#[test]
fn a_first_place_for_a_folder_is_shown() {
    let list = seen(&[("a.rs", Edit::Changed)]);
    let mut p = plan(vec![update("a.rs")]);
    assert!(list.covers(&p));
    p.folders[0].dest_set_up = false;
    assert!(!list.covers(&p));
}

/// Where a disk reads the two names as one, the new one would take the
/// place of the one that stays.
#[test]
fn a_new_case_of_a_name_that_stays_is_shown() {
    let list = seen(&[("Read.md", Edit::Added)]);
    let mut p = plan(vec![
        Change::Add(file("Read.md")),
        Change::RemoveFile("read.md".into()),
    ]);
    p.folders[0].unticked.insert("read.md".into());
    assert!(!list.covers(&p));
}

#[test]
fn another_spelling_of_an_accent_that_stays_is_shown() {
    let (old, new) = ("e\u{301}1.txt", "\u{e9}1.txt");
    let changes = vec![Change::Add(file(new)), Change::RemoveFile(old.into())];
    let mut p = plan(changes);
    let both = seen(&[(old, Edit::Removed), (new, Edit::Added)]);
    assert!(both.covers(&p));
    p.folders[0].unticked.insert(new.into());
    assert!(!seen(&[(old, Edit::Removed)]).covers(&p));
}

#[test]
fn a_folder_is_not_ticked_for_some_of_its_files() {
    let gone = || {
        plan(vec![Change::RemoveDir {
            rel: "old".into(),
            files: 2,
            ignored: 0,
        }])
    };
    let one = seen(&[("old/a", Edit::Removed)]);
    assert_eq!(one.held_back(&gone()), [(Uuid::nil(), "old/a".into())]);
    let all = seen(&[("old/a", Edit::Removed), ("old/b", Edit::Removed)]);
    assert!(all.held_back(&gone()).is_empty());
}

#[test]
fn what_is_unticked_needs_no_look() {
    let list = seen(&[("a.rs", Edit::Changed)]);
    let mut p = plan(vec![update("a.rs"), Change::RemoveFile("theirs.rs".into())]);
    assert!(!list.covers(&p));
    p.folders[0].unticked.insert("theirs.rs".into());
    assert!(list.covers(&p));
    // The file it was for was changed there meanwhile.
    p.folders[0].unticked.insert("a.rs".into());
    assert!(!list.covers(&p));
}

#[test]
fn a_folder_that_goes_goes_with_what_was_listed_alone() {
    let gone = |files, ignored| {
        plan(vec![Change::RemoveDir {
            rel: "old".into(),
            files,
            ignored,
        }])
    };
    let list = seen(&[("old/a", Edit::Removed), ("old/b/c", Edit::Removed)]);
    assert!(list.covers(&gone(2, 0)));
    assert!(!list.covers(&gone(3, 0)));
    assert!(!list.covers(&gone(2, 1)), "ignored files go with it");
}

#[test]
fn a_repository_is_one_line() {
    let list = seen(&[(".git", Edit::Changed), ("sub/.git", Edit::Changed)]);
    let changes = vec![
        update(".git/HEAD"),
        Change::RemoveFile(".git/index.lock".into()),
        Change::Add(file("sub/.git/objects/ab")),
    ];
    assert!(list.covers(&plan(changes.clone())));
    assert!(!seen(&[(".git", Edit::Changed)]).covers(&plan(changes)));
}

#[test]
fn whatever_a_preview_warns_of_is_looked_at() {
    let list = seen(&[("a.rs", Edit::Changed)]);
    let with = |f: fn(&mut Preview)| {
        let mut p = plan(vec![update("a.rs")]);
        f(&mut p);
        list.covers(&p)
    };
    assert!(with(|_| ()));
    assert!(!with(|p| p.warnings.push("Look.".into())));
    assert!(!with(|p| p.description = true));
    assert!(!with(|p| p.request.send_everything = true));
    assert!(!with(|p| p.folders[0].dest_will_be_created = true));
    assert!(!with(|p| p.folders[0].unclaimed = true));
    assert!(!with(|p| p.folders[0].newer = ["a.rs".into()].into()));
    let unproven = |p: &mut Preview| {
        p.folders[0].unproven = std::sync::Arc::new(["a.rs".to_string()].into());
    };
    assert!(!with(unproven));
    assert!(!with(|p| p.folders[0]
        .skipped
        .push(("x".into(), "y".into()))));
    let asks = Seen {
        review: true,
        ..list.clone()
    };
    assert!(!asks.covers(&plan(vec![update("a.rs")])));
    let said = Seen {
        description: true,
        ..list.clone()
    };
    let mut p = plan(vec![update("a.rs")]);
    p.description = true;
    assert!(said.covers(&p));
}
