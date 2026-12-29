//! `find`'s `unproven`: what a pull nobody looks over is told to have
//! taken with no record that the other computer ever had it.

use super::tests::{dir, file, held, man, newer, unproven};
use super::*;
use crate::manifest::compare;

pub(super) fn link(rel: &str, target: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Symlink {
            target: target.into(),
        },
    }
}

/// What `find` says of a transfer from `src` into `dst`, with the record
/// both share and the receiving computer's own.
pub(super) fn found(
    src: &Manifest,
    dst: &Manifest,
    both: Option<&Baseline>,
    own: Option<&Baseline>,
) -> Found {
    let read = Read {
        dst,
        both,
        own,
        usual: None,
        dest_os: Os::Windows,
    };
    find(&compare(src, dst), &read)
}

pub(super) fn all(set: &BTreeSet<String>) -> Vec<&str> {
    set.iter().map(String::as_str).collect()
}

#[test]
fn only_what_the_last_transfer_left_is_proven_to_lose_nothing() {
    let was = [
        file("same.md", 1, 100),
        file("edited.md", 1, 100),
        file("gone.md", 1, 100),
        file("kept/a.md", 1, 100),
        file("kept/b.md", 1, 100),
    ];
    let src = man(vec![
        file("same.md", 2, 500),
        file("edited.md", 2, 500),
        file("both.md", 2, 900),
        file("new.md", 1, 1),
    ]);
    let dst = man(vec![
        // As the last transfer left it, like gone.md and kept/a.md.
        file("same.md", 1, 100),
        // Changed here since, at an earlier time than there.
        file("edited.md", 3, 200),
        // Never on record, and older here than there.
        file("both.md", 4, 300),
        file("gone.md", 1, 100),
        file("made.md", 1, 50),
        dir("kept"),
        file("kept/a.md", 1, 100),
        file("kept/b.md", 9, 100),
    ]);
    let both = held(&was);
    assert_eq!(
        unproven(&src, &dst, Some(&both)),
        ["both.md", "edited.md", "kept", "made.md"]
    );
    // The preview's ticks go by the times where both sides changed, which
    // lets the other computer's later copy through.
    assert_eq!(newer(&src, &dst, Some(&both)), ["kept", "made.md"]);
}

#[test]
fn without_a_record_nothing_this_computer_has_is_proven() {
    let src = man(vec![file("a.md", 1, 300), file("new.md", 1, 1)]);
    let dst = man(vec![
        file("a.md", 2, 200),
        file("c.md", 1, 900),
        dir("d"),
        file("d/x.md", 1, 1),
    ]);
    assert_eq!(unproven(&src, &dst, None), ["a.md", "c.md", "d"]);
}

#[test]
fn a_repository_s_files_need_proof_too_and_an_empty_folder_none() {
    let was = [file(".git/HEAD", 1, 100), file(".git/index", 1, 100)];
    let src = man(vec![
        dir(".git"),
        file(".git/HEAD", 2, 500),
        file(".git/index", 2, 500),
    ]);
    let dst = man(vec![
        dir(".git"),
        file(".git/HEAD", 1, 100),
        file(".git/index", 3, 600),
        dir("empty"),
        dir("empty/inside"),
    ]);
    let both = held(&was);
    assert_eq!(unproven(&src, &dst, Some(&both)), [".git/index"]);
}

#[test]
fn a_name_added_in_other_case_writes_over_the_one_there() {
    // The other computer renamed `plan.txt`, and this disk holds one of
    // the two names: adding the new one writes into the old one's file.
    let plan = Plan {
        changes: vec![Change::Add(file("Plan.txt", 1, 100))],
        ..Default::default()
    };
    let dst = man(vec![file("plan.txt", 9, 900)]);
    let both = held(&[file("plan.txt", 1, 100)]);
    let found = |both: Option<&Baseline>, dest_os| {
        let read = Read {
            dst: &dst,
            both,
            own: None,
            usual: None,
            dest_os,
        };
        find(&plan, &read).unproven.into_iter().collect::<Vec<_>>()
    };
    // Changed here since, or never transferred.
    assert_eq!(found(Some(&both), Os::Windows), ["Plan.txt"]);
    assert_eq!(found(None, Os::MacOs), ["Plan.txt"]);
    // A disk that tells them apart keeps both.
    assert!(found(Some(&both), Os::Linux).is_empty());
    // As the last transfer left it, nothing is lost.
    let same = held(&[file("plan.txt", 9, 900)]);
    assert!(found(Some(&same), Os::Windows).is_empty());
}

/// The other computer moved the project with a third one since, so the
/// two share no record. This computer started their last transfer and
/// kept what both held then.
#[test]
fn this_computer_s_own_record_proves_what_is_still_as_it_was_and_moves_no_tick() {
    let was = [
        file("plan.txt", 1, 100),
        file("data/fetched.csv", 1, 100),
        file("edited.md", 1, 100),
        file("old/a.md", 1, 100),
    ];
    // Changed there since, with `data` and `old` removed.
    let src = man(vec![file("plan.txt", 2, 500), file("edited.md", 2, 500)]);
    let dst = man(vec![
        file("plan.txt", 1, 100),
        dir("data"),
        file("data/fetched.csv", 1, 100),
        // Changed here since, and made here since.
        file("edited.md", 3, 900),
        file("made.md", 1, 50),
        dir("old"),
        file("old/a.md", 1, 100),
        file("old/b.md", 1, 100),
    ]);
    let own = held(&was);
    let (with, without) = (
        found(&src, &dst, None, Some(&own)),
        found(&src, &dst, None, None),
    );
    assert_eq!(
        all(&without.unproven),
        ["data", "edited.md", "made.md", "old", "plan.txt"]
    );
    assert_eq!(all(&with.unproven), ["edited.md", "made.md", "old"]);
    // It doesn't say what the other computer has now, so the window's
    // ticks, and what the next record keeps, are as with no record.
    assert_eq!(all(&with.newer), ["edited.md"]);
    assert_eq!(with.newer, without.newer);
    assert!(with.before.is_empty());
    // Beside a record both share, that one alone says which side changed.
    let both = held(&[file("made.md", 1, 50)]);
    let shared = found(&src, &dst, Some(&both), None);
    let and_own = found(&src, &dst, Some(&both), Some(&own));
    assert_eq!(and_own.newer, shared.newer);
    assert_eq!(and_own.before, shared.before);
}

/// What the ignore list leaves out is in no scan and on no record, and it
/// goes with the folder it is in.
#[test]
fn what_the_ignore_list_leaves_out_goes_with_its_folder_unproven() {
    let was = [
        file("drafts/a.md", 1, 100),
        file("notes/a.md", 1, 100),
        file("kept/a.md", 1, 100),
    ];
    // Removed there, apart from `notes`, which is a file there now.
    let src = man(vec![file("notes", 1, 500)]);
    let mut dst = man(vec![
        dir("drafts"),
        file("drafts/a.md", 1, 100),
        dir("kept"),
        file("kept/a.md", 1, 100),
        dir("notes"),
        file("notes/a.md", 1, 100),
    ]);
    let both = held(&was);
    assert!(unproven(&src, &dst, Some(&both)).is_empty());
    // Built here since, say, under a folder the ignore list leaves out.
    let ignored = [("", 2), ("drafts", 1), ("notes", 1)];
    dst.ignored_in_dir = ignored.map(|(dir, n)| (dir.to_string(), n)).into();
    assert_eq!(unproven(&src, &dst, Some(&both)), ["drafts", "notes"]);
    // The window counts them on the line, and ticks it as before.
    assert!(newer(&src, &dst, Some(&both)).is_empty());
    // Finder's file, say, which nobody made: no work goes with it,
    dst.clutter_in_dir = dst.ignored_in_dir.clone();
    assert!(unproven(&src, &dst, Some(&both)).is_empty());
    // unless something that was made is beside it.
    dst.ignored_in_dir.insert("drafts".into(), 2);
    assert_eq!(unproven(&src, &dst, Some(&both)), ["drafts"]);
}

#[test]
fn a_folder_goes_whole_for_a_file_added_in_other_case() {
    // `Kit` is a file there and `kit` a folder here, on a disk that holds
    // one of the two names.
    let add = |e: Entry| Plan {
        changes: vec![Change::Add(e)],
        ..Default::default()
    };
    let mut dst = man(vec![
        dir("kit"),
        file("kit/mine.txt", 1, 100),
        dir("kit/sub"),
        file("kit/sub/more.txt", 1, 100),
    ]);
    let found = |plan: &Plan, dst: &Manifest, both: Option<&Baseline>, dest_os| {
        let read = Read {
            dst,
            both,
            own: None,
            usual: None,
            dest_os,
        };
        find(plan, &read).unproven.into_iter().collect::<Vec<_>>()
    };
    let a_file = add(file("Kit", 1, 100));
    // Never transferred, or with something in it changed here since.
    assert_eq!(found(&a_file, &dst, None, Os::Windows), ["Kit"]);
    let part = held(&[file("kit/mine.txt", 1, 100)]);
    assert_eq!(found(&a_file, &dst, Some(&part), Os::Windows), ["Kit"]);
    // A link takes the folder's place just so.
    assert_eq!(
        found(&add(link("Kit", "x")), &dst, None, Os::Windows),
        ["Kit"]
    );
    // A disk that tells the names apart keeps both.
    assert!(found(&a_file, &dst, None, Os::Linux).is_empty());
    // A folder of that name only renames the one here, with all in it.
    assert!(found(&add(dir("Kit")), &dst, None, Os::Windows).is_empty());
    // All of it as the last transfer left it: nothing is lost,
    let whole = held(&[
        file("kit/mine.txt", 1, 100),
        file("kit/sub/more.txt", 1, 100),
    ]);
    assert!(found(&a_file, &dst, Some(&whole), Os::Windows).is_empty());
    // unless the ignore list leaves something in it out.
    dst.ignored_in_dir = [("kit".to_string(), 1)].into();
    assert_eq!(found(&a_file, &dst, Some(&whole), Os::Windows), ["Kit"]);
    assert!(found(&add(dir("Kit")), &dst, None, Os::Windows).is_empty());
}
