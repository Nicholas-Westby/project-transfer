//! Transfers from the cards on a project's page while both computers have
//! changes: each moves what its own card lists, and what the other computer
//! did stays as it is.

use crate::core_support::batch::{paired, project, read};
use crate::core_support::wait_soon as wait;
use project_transfer::core::{Action, AppCore, TransferState, UiState};
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::TransferRequest;
use project_transfer::transfer::check::{Found, Side};
use project_transfer::transfer::listed::{Listed, Listing, MOST};
use project_transfer::transfer::seen::Seen;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `web` on A and B, the same on both, and where each of them has it.
pub(crate) fn shared(da: &Path, a: &AppCore, b: &AppCore) -> (ProjectId, PathBuf, PathBuf) {
    let files = [("one.txt", "1"), ("old/a.txt", "a"), ("old/b.txt", "b")];
    let web = project(a, da, "web", &files);
    a.act(Action::Prepare(request(b, web, Direction::Push, false)));
    wait(a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    a.act(Action::Execute);
    wait(a, "the push to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    a.act(Action::DismissTransfer);
    a.settle();
    let s = b.state();
    let there = s.project(web).unwrap().folders[0].local_path.clone();
    (web, da.join("src/web"), there.unwrap())
}

pub(crate) fn request(
    b: &AppCore,
    project: ProjectId,
    direction: Direction,
    some: bool,
) -> TransferRequest {
    TransferRequest {
        peer: b.state().me.id,
        project,
        direction,
        send_everything: false,
        only_chosen: some,
    }
}

/// What a check on A finds once it is as `done` wants it.
pub(crate) fn listed(
    a: &AppCore,
    web: ProjectId,
    done: impl Fn(&Listing) -> bool,
) -> (Arc<Listing>, Option<Side>) {
    a.act(Action::CheckChanges(Some(web)));
    wait(a, "the check", |s| {
        s.changes.checked.get(&web).is_some_and(|c| done(&c.list))
    });
    let c = a.state().changes.checked[&web].clone();
    let Ok(Found::Newer(n)) = c.found else {
        panic!("{:?}", c.found)
    };
    (c.list, n.description)
}

pub(crate) fn all_of(files: &[Listed], description: bool) -> Seen {
    Seen {
        files: files.to_vec(),
        description,
        ..Default::default()
    }
}

/// Runs `seen` from A at once, and returns what the strip says of it.
pub(crate) fn at_once(a: &AppCore, req: TransferRequest, seen: Seen) -> String {
    // By when it was said: a line that says the same as the one before it
    // takes that one's place.
    let last = |s: &UiState| s.activity.last().map(|l| l.at_ms);
    let before = last(&a.state());
    a.act(Action::Transfer(req, seen));
    wait(a, "it to go without a preview", |s| {
        assert!(!matches!(s.transfer, TransferState::Ready(_)), "a preview");
        matches!(s.transfer, TransferState::Idle) && last(s) > before
    });
    a.state().activity.last().unwrap().text.clone()
}

fn described(s: &UiState, web: ProjectId, text: &str) -> bool {
    s.project(web).unwrap().description.text == text
}

#[test]
fn a_push_of_one_change_leaves_all_that_the_other_computer_did() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    // A background check can see the file changes before the queued
    // description edit. Finish that edit before making the files observable.
    a.act(Action::SetDescription(web, "Mine".into()));
    a.settle();
    std::fs::write(here.join("one.txt"), "1 more").unwrap();
    std::fs::remove_dir_all(there.join("old")).unwrap();
    for n in 0..40 {
        std::fs::write(there.join(format!("new-{n}.txt")), "new").unwrap();
    }
    let (list, side) = listed(&a, web, |l| l.here.len() == 1 && l.there.len() == 42);
    assert_eq!(side, Some(Side::Here));
    let req = request(&b, web, Direction::Push, true);
    let said = at_once(&a, req, all_of(&list.here, true));
    assert!(
        said.starts_with("Pushed 1 file and the description to "),
        "{said}"
    );
    assert_eq!(read(&there.join("one.txt")), "1 more");
    assert!(!there.join("old").exists(), "its removal stays");
    assert_eq!(read(&there.join("new-7.txt")), "new");
    wait(&b, "the description", |s| described(s, web, "Mine"));
    // All of the other side is still there to pull, at once too.
    let (list, side) = listed(&a, web, |l| l.here.is_empty() && l.there.len() == 42);
    assert_eq!(side, None);
    let req = request(&b, web, Direction::Pull, true);
    at_once(&a, req, all_of(&list.there, false));
    assert!(!here.join("old").exists());
    assert_eq!(read(&here.join("new-7.txt")), "new");
}

/// With no file to go, a push still has to begin a folder for it.
#[test]
fn a_description_alone_goes_either_way() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::write(there.join("theirs.txt"), "theirs").unwrap();
    a.act(Action::SetDescription(web, "Mine".into()));
    a.settle();
    listed(&a, web, |l| l.there.len() == 1);
    let req = request(&b, web, Direction::Push, true);
    let said = at_once(&a, req, all_of(&[], true));
    assert!(said.starts_with("Pushed the description to "), "{said}");
    wait(&b, "the description", |s| described(s, web, "Mine"));
    std::fs::write(here.join("one.txt"), "1 more").unwrap();
    b.act(Action::SetDescription(web, "Theirs".into()));
    b.settle();
    let req = request(&b, web, Direction::Pull, true);
    let said = at_once(&a, req, all_of(&[], true));
    assert!(said.starts_with("Pulled the description from "), "{said}");
    assert!(described(&a.state(), web, "Theirs"));
    assert!(!here.join("theirs.txt").exists());
    assert_eq!(read(&here.join("one.txt")), "1 more");
}

/// The review of a list that was cut short has ticked what the list had no
/// room for, and nothing that this computer changed.
#[test]
fn more_than_a_list_holds_is_ticked_in_the_review() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    std::fs::write(here.join("one.txt"), "1 more").unwrap();
    std::fs::remove_file(there.join("old/a.txt")).unwrap();
    std::fs::create_dir(there.join("new")).unwrap();
    for n in 0..MOST + 5 {
        std::fs::write(there.join(format!("new/{n}.txt")), "new").unwrap();
    }
    let (list, _) = listed(&a, web, |l| l.cut_there && l.here.len() == 1);
    let (left, ticked) = list.there.split_at(1);
    let seen = Seen {
        left: left.to_vec(),
        review: true,
        cut: true,
        ..all_of(ticked, false)
    };
    let req = request(&b, web, Direction::Pull, true);
    a.act(Action::Transfer(req, seen));
    wait(&a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    let TransferState::Ready(p) = a.state().transfer.clone() else {
        unreachable!()
    };
    let c = p.counts();
    assert_eq!((c.added as usize, c.removed_files), (MOST + 4, 1));
    assert_eq!((c.changed, c.unticked), (0, 2), "one.txt and the unticked");
    assert!(p.folders[0].is_unticked("one.txt") && p.folders[0].is_unticked(&left[0].rel));
}
