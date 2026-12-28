//! Two app cores whose push leaves an entry that cannot be applied: both
//! activity strips warn. Apart from the tests that capture the log, since
//! these cores log from threads of their own.

use crate::core_support::*;
#[cfg(unix)]
use project_transfer::core::Stopped;
use project_transfer::core::{Action, ActivityKind, AppCore, TransferState};
use project_transfer::model::Direction;
#[cfg(unix)]
use project_transfer::net::Place;
use project_transfer::transfer::TransferRequest;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

/// Previews a push, runs `meanwhile`, then confirms it and waits for the end.
fn push_through(a: &AppCore, req: &TransferRequest, meanwhile: impl FnOnce()) {
    a.act(Action::Prepare(req.clone()));
    wait(a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    meanwhile();
    a.act(Action::Execute);
    wait(a, "the push to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    a.act(Action::DismissTransfer);
}

/// A folder takes the place of `same.txt`, so its time cannot be fixed.
fn folder_in_the_way(root: &Path) {
    std::fs::remove_file(root.join("same.txt")).unwrap();
    std::fs::create_dir(root.join("same.txt")).unwrap();
}

#[test]
fn both_activity_strips_warn_when_entries_could_not_be_applied() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = start_pairing(da.path(), db.path());
    b.act(Action::AnswerPair(Some(ALL)));
    a.act(Action::ConfirmPairCode(true));
    let b_id = b.state().me.id;
    wait(&a, "B to be online", |s| {
        s.peer(b_id).is_some_and(|v| v.online)
    });
    let src = da.path().join("src/app");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("same.txt"), "same").unwrap();
    a.act(Action::CreateProject {
        name: "Garden".into(),
        folder: src.clone(),
    });
    a.settle();
    let req = TransferRequest {
        peer: b_id,
        project: a.state().projects[0].id,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    };
    push_through(&a, &req, || {});

    let older = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let same = File::options().write(true).open(src.join("same.txt"));
    same.unwrap().set_modified(older).unwrap();
    push_through(&a, &req, || folder_in_the_way(&db.path().join("Dev/app")));

    let s = a.state();
    let line = s
        .activity
        .iter()
        .rev()
        .find(|l| l.text.starts_with("Pushed"));
    let line = line.expect("a line for the push");
    assert_eq!(line.kind, ActivityKind::Warn, "{}", line.text);
    assert!(line.text.contains("1 could not be copied"), "{}", line.text);
    // Says where to look, since the summary that listed it closes.
    assert!(
        line.text.contains("log folder in Settings"),
        "{}",
        line.text
    );
    wait(&b, "B to warn about what it refused", |s| {
        s.activity.iter().any(|l| {
            l.kind == ActivityKind::Warn
                && l.text.contains("1 could not be written")
                && l.text.contains("log folder in Settings")
        })
    });
}

/// Fails A's preview of a push of `req`, with `locked` unreadable while it
/// compares, and returns why it stopped and A's last activity line.
#[cfg(unix)]
fn preview_without(a: &AppCore, req: &TransferRequest, locked: &Path) -> (Stopped, String) {
    use std::os::unix::fs::PermissionsExt;
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(locked, mode(0o000)).unwrap();
    a.act(Action::Prepare(req.clone()));
    wait(a, "the preview to stop", |s| {
        matches!(s.transfer, TransferState::Failed(_))
    });
    std::fs::set_permissions(locked, mode(0o755)).unwrap();
    let (state, line) = {
        let s = a.state();
        (s.transfer.clone(), s.activity.last().unwrap().text.clone())
    };
    a.act(Action::DismissTransfer);
    a.settle();
    let TransferState::Failed(stopped) = state else {
        unreachable!()
    };
    (stopped, line)
}

/// Each computer keeps the project at its own path, which reads the same in
/// an error from either: where it happened says which one to fix.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_says_which_computer_it_is_on() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = batch::paired(da.path(), db.path());
    let app = batch::project(&a, da.path(), "app", &[("a.txt", "a")]);
    let req = TransferRequest {
        peer: b.state().me.id,
        project: app,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    };
    push_through(&a, &req, || {});
    let b_name = b.state().me.name.clone();

    let (there, line) = preview_without(&a, &req, &db.path().join("Dev/app"));
    assert_eq!((there.place, there.writing), (Some(Place::Peer), false));
    assert!(there.why.starts_with("Could not read "), "{}", there.why);
    let on_b = format!("This happened on {b_name}.");
    assert!(
        line.starts_with("Could not prepare the push: Could not read "),
        "{line}"
    );
    assert!(line.ends_with(&on_b), "{line}");

    let (here, line) = preview_without(&a, &req, &da.path().join("src/app"));
    assert_eq!((here.place, here.writing), (Some(Place::Here), false));
    assert!(here.why.starts_with("Could not read "), "{}", here.why);
    assert!(line.ends_with("This happened on this computer."), "{line}");
}
