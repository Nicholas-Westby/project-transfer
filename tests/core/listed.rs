//! A transfer from the list a check found: it runs at once while every line
//! is still as it was shown, and opens the preview for anything else. Also
//! which projects are checked, and what the inbox hears of a push.

use crate::core_support::batch::{paired, project, read};
use crate::core_support::wait_soon as wait;
use project_transfer::core::{Action, AppCore, TransferState};
use project_transfer::model::project_groups::GroupEdit;
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::TransferRequest;
use project_transfer::transfer::listed::Listing;
use project_transfer::transfer::seen::Seen;
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

fn ask(b: &AppCore, project: ProjectId, only_chosen: bool) -> TransferRequest {
    TransferRequest {
        peer: b.state().me.id,
        project,
        direction: Direction::Push,
        send_everything: false,
        only_chosen,
    }
}

/// `web` on both, the same, and then two files of it changed on A.
fn changed(da: &Path, a: &AppCore, b: &AppCore) -> (ProjectId, Arc<Listing>) {
    let files = [("one.txt", "1"), ("two.txt", "2"), ("same.txt", "=")];
    let web = project(a, da, "web", &files);
    a.act(Action::Prepare(ask(b, web, false)));
    wait(a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    a.act(Action::Execute);
    done(a);
    let folder = da.join("src/web");
    std::fs::write(folder.join("one.txt"), "1 more").unwrap();
    std::fs::write(folder.join("two.txt"), "2 more").unwrap();
    a.act(Action::CheckChanges(Some(web)));
    let list =
        |s: &project_transfer::core::UiState| Some(s.changes.checked.get(&web)?.list.clone());
    wait(a, "both files to be listed", |s| {
        list(s).is_some_and(|l| l.recorded && l.here.len() == 2)
    });
    let list = list(&a.state()).unwrap();
    (web, list)
}

fn done(a: &AppCore) {
    wait(a, "the transfer to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    a.act(Action::DismissTransfer);
    a.settle();
}

fn seen(list: &Listing, rel: &str) -> Seen {
    let files = list.here.iter().filter(|l| rel.is_empty() || l.rel == rel);
    Seen {
        files: files.cloned().collect(),
        description: false,
        review: false,
    }
}

/// Where B has the project's folder.
fn there(b: &AppCore, web: ProjectId) -> std::path::PathBuf {
    let s = b.state();
    let p = s.project(web).unwrap();
    p.folders[0].local_path.clone().unwrap()
}

#[test]
fn what_was_shown_goes_at_once_and_an_unticked_file_stays() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, list) = changed(da.path(), &a, &b);
    a.act(Action::Transfer(ask(&b, web, true), seen(&list, "one.txt")));
    // No sheet to close, and what went isn't offered again meanwhile.
    let mut sheets = 0;
    loop {
        let s = a.state().clone();
        let here = &s.changes.checked[&web].list.here;
        match &s.transfer {
            TransferState::Idle if here.len() == 1 => break,
            TransferState::Idle => assert!(s.activity.len() < 200),
            TransferState::Preparing | TransferState::Running { .. } => sheets += 1,
            other => panic!("{other:?}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(sheets < 10_000, "the push hangs");
    }
    let s = a.state().clone();
    let last = &s.activity.last().unwrap().text;
    assert!(last.starts_with("Pushed 1 file to "), "{last}");
    assert!(last.ends_with("Left 1 other file as it was."), "{last}");
    let there = there(&b, web);
    assert_eq!(read(&there.join("one.txt")), "1 more");
    assert_eq!(read(&there.join("two.txt")), "2");
    // It is still to send, and the inbox of B heard of both pushes.
    wait(&a, "what is left", |s| {
        let c = s.changes.checked.get(&web);
        c.is_some_and(|c| c.list.here.len() == 1 && c.list.here[0].rel == "two.txt")
    });
    wait(&b, "both arrivals", |s| s.arrivals.len() == 2);
    let last = b.state().arrivals[0].clone();
    assert!((last.files, last.failed, last.asked) == (1, 0, false));
    // The first push only brought files; this one replaced one.
    let kept: Vec<_> = b.state().arrivals.iter().map(|a| a.kept).collect();
    assert_eq!(kept, [1, 0]);
    b.act(Action::DismissArrivals(vec![last.id]));
    b.settle();
    assert_eq!(b.state().arrivals.len(), 1);
}

/// The strip has room for how many, a sheet for which and why.
#[test]
fn files_that_could_not_be_written_are_named_in_a_sheet() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // B can't read its recovery history, so it replaces no file.
    let history = db.path().join("home/recovery");
    std::fs::create_dir_all(&history).unwrap();
    std::fs::write(history.join("1.ptv"), "no header").unwrap();
    let (a, b) = paired(da.path(), db.path());
    let (web, list) = changed(da.path(), &a, &b);
    a.act(Action::Transfer(ask(&b, web, false), seen(&list, "")));
    wait(
        &a,
        "the sheet",
        |s| matches!(&s.transfer, TransferState::Finished(sum) if sum.failures.len() == 2),
    );
    assert_eq!(a.state().changes.checked[&web].list.here.len(), 2);
}

#[test]
fn a_change_since_the_list_opens_the_preview_and_writes_nothing() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, list) = changed(da.path(), &a, &b);
    let there = there(&b, web);
    // The other computer changed one of them too: a push would replace it.
    std::fs::write(there.join("one.txt"), "theirs, longer").unwrap();
    a.act(Action::Transfer(ask(&b, web, false), seen(&list, "")));
    wait(&a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(matches!(a.state().transfer, TransferState::Ready(_)));
    assert_eq!(read(&there.join("one.txt")), "theirs, longer");
    assert_eq!(read(&there.join("two.txt")), "2");
}

#[test]
fn every_project_of_the_shown_group_is_checked_and_no_other() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, _b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("a.txt", "a")]);
    let old = project(&a, da.path(), "old", &[("b.txt", "b")]);
    let id = Uuid::new_v4();
    let edit = GroupEdit::Create {
        id,
        name: "Archive".into(),
        projects: vec![old],
    };
    a.act(Action::GroupProjects(edit));
    a.settle();
    let me = a.state().me.clone();
    assert!(me.checks(web) && !me.checks(old));
    a.act(Action::CheckChanges(None));
    wait(&a, "the shown one", |s| {
        s.changes.checked.contains_key(&web) && !s.changes.checked.contains_key(&old)
    });
    a.act(Action::GroupProjects(GroupEdit::Show(Some(id))));
    wait(&a, "the other group's", |s| {
        s.changes.checked.contains_key(&old)
    });
}
