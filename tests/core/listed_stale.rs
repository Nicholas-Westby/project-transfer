//! Transfers from the cards on a project's page once the list is no longer
//! true: what the other computer did meanwhile stays as it is, and so does
//! everything that was unticked.

use crate::core_support::batch::{paired, read};
use crate::core_support::wait_soon as wait;
use crate::listed_sides::{all_of, at_once, listed, request, shared};
use project_transfer::core::{Action, AppCore, TransferState};
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::Preview;
use project_transfer::transfer::check::Found;
use project_transfer::transfer::listed::{Listed, Listing};
use project_transfer::transfer::seen::{DIFFERS, Seen};
use std::path::Path;

/// The preview that `seen` opens on A.
fn review(a: &AppCore, b: &AppCore, web: ProjectId, some: bool, seen: Seen) -> Preview {
    a.act(Action::Transfer(
        request(b, web, Direction::Push, some),
        seen,
    ));
    wait(a, "the preview", |s| {
        assert!(!matches!(s.transfer, TransferState::Running { .. }));
        matches!(s.transfer, TransferState::Ready(_))
    });
    let TransferState::Ready(p) = a.state().transfer.clone() else {
        unreachable!()
    };
    p
}

fn shut(a: &AppCore) {
    a.act(Action::DismissTransfer);
    a.settle();
}

fn confirmed(a: &AppCore) {
    a.act(Action::Execute);
    wait(a, "the push to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    shut(a);
}

/// The line of `rel` ticked, and the ones beside it unticked.
fn only(list: &Listing, rel: &str) -> Seen {
    let (files, left): (Vec<Listed>, _) = list.here.iter().cloned().partition(|l| l.rel == rel);
    Seen {
        left,
        ..all_of(&files, false)
    }
}

/// The other computer removed the ticked one itself, so the folder there has
/// as many files as were to go, and another one.
#[test]
fn an_unticked_file_never_goes_with_the_folder_it_is_in() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::remove_dir_all(here.join("old")).unwrap();
    let (list, _) = listed(&a, web, |l| l.here.len() == 2);
    let seen = only(&list, "old/a.txt");
    // Only some of it is to go, which no line of a preview can do.
    let p = review(&a, &b, web, true, seen.clone());
    assert!(p.folders[0].is_unticked("old"));
    shut(&a);
    std::fs::remove_file(there.join("old/a.txt")).unwrap();
    let p = review(&a, &b, web, true, seen);
    assert!(p.folders[0].is_unticked("old"));
    // Compared again, as for a new ignore rule, it still isn't.
    a.act(Action::AddIgnore {
        project: Some(web),
        pattern: "*.bak".into(),
        alongside: None,
    });
    wait(
        &a,
        "it to be compared again",
        |s| matches!(&s.transfer, TransferState::Ready(p) if p.folders[0].is_unticked("old")),
    );
    shut(&a);
    assert_eq!(read(&there.join("old/b.txt")), "b");
    // Ticked, it goes with the folder.
    at_once(
        &a,
        request(&b, web, Direction::Push, false),
        all_of(&list.here[1..], false),
    );
    assert!(!there.join("old").exists());
}

/// However the push was started, it replaces nothing that its user hasn't
/// been told about.
#[test]
fn a_file_changed_there_since_starts_unticked_and_the_preview_says_so() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::write(here.join("one.txt"), "1 mine").unwrap();
    std::fs::write(here.join("two.txt"), "2").unwrap();
    let (list, _) = listed(&a, web, |l| l.here.len() == 2);
    std::fs::write(there.join("one.txt"), "1 theirs, longer").unwrap();
    for (some, folded) in [(true, false), (false, false), (true, true), (false, true)] {
        let seen = Seen {
            review: folded,
            ..all_of(&list.here, false)
        };
        let p = review(&a, &b, web, some, seen);
        let f = &p.folders[0];
        assert!(f.is_unticked("one.txt") && !f.is_unticked("two.txt"));
        assert!(f.held.contains("one.txt"), "{:?}", f.held);
        let differs = p.warnings.iter().any(|w| w == DIFFERS);
        assert_eq!(differs, !folded, "{:?}", p.warnings);
        shut(&a);
    }
    review(&a, &b, web, true, all_of(&list.here, false));
    confirmed(&a);
    assert_eq!(read(&there.join("one.txt")), "1 theirs, longer");
    assert_eq!(read(&there.join("two.txt")), "2");
}

/// The list had one line, and nothing of the other computer's. By now that
/// one has removed a folder, added files and changed one.
#[test]
fn a_push_of_one_line_never_turns_into_one_of_everything() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::write(here.join("two.txt"), "2").unwrap();
    let (list, _) = listed(&a, web, |l| l.here.len() == 1 && l.there.is_empty());
    std::fs::remove_dir_all(there.join("old")).unwrap();
    std::fs::write(there.join("one.txt"), "1 theirs, longer").unwrap();
    for n in 0..40 {
        std::fs::write(there.join(format!("new-{n}.txt")), "new").unwrap();
    }
    let req = request(&b, web, Direction::Push, false);
    let said = at_once(&a, req, all_of(&list.here, false));
    assert!(said.starts_with("Pushed 1 file to "), "{said}");
    assert_eq!(read(&there.join("two.txt")), "2");
    assert_eq!(read(&there.join("one.txt")), "1 theirs, longer");
    assert!(!there.join("old").exists(), "its removal stays");
    assert_eq!(read(&there.join("new-7.txt")), "new");
}

fn names(dir: &Path) -> Vec<String> {
    let all = std::fs::read_dir(dir).unwrap();
    let mut all: Vec<_> = all
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

/// Two lines, the old name and the new one. Most disks hold them for one.
#[test]
fn a_new_case_of_a_name_goes_at_once_unless_the_old_one_is_to_stay() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::rename(here.join("one.txt"), here.join("One.txt")).unwrap();
    let (list, _) = listed(&a, web, |l| l.here.len() == 2);
    let one_name = there.join("ONE.TXT").exists();
    let seen = only(&list, "One.txt");
    if one_name {
        let p = review(&a, &b, web, true, seen);
        assert!(p.folders[0].is_unticked("One.txt"), "it takes the other");
        shut(&a);
        assert_eq!(names(&there), ["old", "one.txt"]);
    }
    let all = all_of(&list.here, false);
    at_once(&a, request(&b, web, Direction::Push, false), all);
    assert_eq!(names(&there), ["One.txt", "old"]);
}

/// On a Mac also a name whose accents alone are stored another way, or one
/// with "ss" for "ß". Once it went, there is nothing left to list.
#[test]
fn a_new_spelling_of_a_name_goes_at_once_unless_the_old_one_is_to_stay() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    let push = || request(&b, web, Direction::Push, false);
    for (old, new) in [("Cafe\u{301}.md", "Caf\u{e9}.md"), ("Fuß.md", "Fuss.md")] {
        std::fs::write(here.join(old), "both have it").unwrap();
        if !here.join(new).exists() {
            return; // Only a Mac's disk takes the two for one.
        }
        let (list, _) = listed(&a, web, |l| l.here.len() == 1);
        at_once(&a, push(), all_of(&list.here, false));
        std::fs::rename(here.join(old), here.join(new)).unwrap();
        let (list, _) = listed(&a, web, |l| l.here.len() == 2);
        for half in [new, old] {
            let p = review(&a, &b, web, true, only(&list, half));
            assert!(p.folders[0].is_unticked(new), "{half} takes the other");
            assert_eq!(p.folders[0].chosen().count(), 0, "{half}");
            shut(&a);
            assert!(names(&there).iter().any(|n| n == old), "{half}");
        }
        at_once(&a, push(), all_of(&list.here, false));
        assert!(
            names(&there).iter().any(|n| n == new),
            "{:?}",
            names(&there)
        );
        a.act(Action::CheckChanges(Some(web)));
        wait(&a, "the next check to find nothing", |s| {
            let checked = s.changes.checked.get(&web);
            checked.is_some_and(|c| c.found == Ok(Found::Same))
        });
    }
}
