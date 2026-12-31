//! Checks for changes between two app cores on 127.0.0.1, driven through
//! actions as the window would: a starred project is compared with the
//! selected computer when starred, after a transfer and when asked, and
//! not at all while checks are off. The window learns when the next round
//! is due.

use crate::core_support::batch::{paired, project};
// The app also looks by itself, every half a minute at the most.
use crate::core_support::wait_soon as wait;
use project_transfer::core::{Action, AppCore, TransferState, UiState};
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::TransferRequest;
use project_transfer::transfer::check::{Found, Newer};
use project_transfer::transfer::projects::now_ms;
use std::time::{Duration, SystemTime};

/// What the last check of `id` found, when it could compare the copies.
fn found(s: &UiState, id: ProjectId) -> Option<Found> {
    s.changes
        .checked
        .get(&id)
        .and_then(|c| c.found.clone().ok())
}

/// Whether the window says the next round is due `minutes` after the start
/// of one that began at `since` or later.
fn next_in(s: &UiState, minutes: i64, since: i64) -> bool {
    let after = |at: i64| at + minutes * 60_000;
    let due = after(since)..=after(now_ms());
    s.changes.next_ms.is_some_and(|next| due.contains(&next))
}

/// Pushes `project` from `a` to `b`, the preview as it comes.
fn push(a: &AppCore, b: &AppCore, project: ProjectId) {
    a.act(Action::Prepare(TransferRequest {
        peer: b.state().me.id,
        project,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait(a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    a.act(Action::Execute);
}

#[test]
fn a_starred_project_is_checked_when_starred_after_a_transfer_and_when_asked() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::SetWatch {
        on: true,
        every_min: 15,
        shown_group: false,
    });

    a.act(Action::Star(web, true));
    wait(&a, "the check a star asks for", |s| {
        found(s, web) == Some(Found::NotThere { files: 1 })
    });
    assert!(a.state().me.watch.starred.contains(&web));

    push(&a, &b, web);
    wait(&a, "the check after the push", |s| {
        found(s, web) == Some(Found::Same)
    });

    let there = db.path().join("Dev/web/index.html");
    std::fs::write(&there, "<p>hello from there</p>").unwrap();
    a.act(Action::CheckChanges(Some(web)));
    let one_there = Found::Newer(Newer {
        here: 0,
        there: 1,
        description: None,
    });
    wait(&a, "the check asked for", |s| {
        found(s, web).as_ref() == Some(&one_there)
    });
    wait(&a, "the round to end", |s| s.changes.checking.is_none());

    a.act(Action::Star(web, false));
    a.settle();
    let s = a.state();
    assert!(!s.changes.checked.contains_key(&web));
    assert!(s.me.watch.starred.is_empty());
}

#[test]
fn turned_off_nothing_is_checked_until_it_is_on_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, _b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::Star(web, true));
    wait(&a, "the first check", |s| {
        s.changes.checked.contains_key(&web)
    });

    a.act(Action::SetWatch {
        on: false,
        every_min: 15,
        shown_group: false,
    });
    a.settle();
    assert!(a.state().changes.checked.is_empty());
    a.act(Action::CheckChanges(Some(web)));
    a.act(Action::CheckChanges(None));
    a.settle();
    std::thread::sleep(Duration::from_millis(500));
    assert!(a.state().changes.checked.is_empty());
    // The star stays for when checks come back.
    assert!(a.state().me.watch.starred.contains(&web));

    a.act(Action::SetWatch {
        on: true,
        every_min: 30,
        shown_group: false,
    });
    wait(&a, "the check turning on asks for", |s| {
        s.changes.checked.contains_key(&web)
    });
    assert_eq!(a.state().me.watch.every_min, 30);
}

#[test]
fn the_window_learns_when_the_next_round_is_due() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, _b) = paired(da.path(), db.path());
    // The group that shows is checked too, so the first round can come before
    // the star.
    let before = now_ms();
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::Star(web, true));
    wait(&a, "the next round, 15 minutes after the first", |s| {
        next_in(s, 15, before)
    });

    a.act(Action::SetWatch {
        on: true,
        every_min: 30,
        shown_group: false,
    });
    wait(&a, "the next round, 30 minutes after it", |s| {
        next_in(s, 30, before)
    });

    a.act(Action::SetWatch {
        on: false,
        every_min: 30,
        shown_group: false,
    });
    a.settle();
    assert_eq!(a.state().changes.next_ms, None);
}

#[test]
fn a_new_interval_takes_away_the_time_worked_out_for_the_old_one() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let before = now_ms();
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::Star(web, true));
    wait(&a, "the next round, 15 minutes after the first", |s| {
        next_in(s, 15, before)
    });
    // Offline, like during a transfer, the new time can't be worked out
    // until the checks can run again.
    let theirs = b.state().me.id;
    drop(b);
    wait(&a, "the other computer to go offline", |s| {
        s.peer(theirs).is_some_and(|p| !p.online)
    });
    a.act(Action::SetWatch {
        on: true,
        every_min: 30,
        shown_group: false,
    });
    a.settle();
    assert_eq!(a.state().changes.next_ms, None);
}

#[test]
fn deleting_a_starred_project_takes_its_star_away() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, _b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::Star(web, true));
    wait(&a, "the first check", |s| {
        s.changes.checked.contains_key(&web)
    });
    a.act(Action::DeleteProject(web));
    a.settle();
    let s = a.state();
    assert!(s.me.watch.starred.is_empty());
    assert!(s.changes.checked.is_empty());
}

#[test]
fn a_push_into_the_project_made_there_moves_the_star_to_its_id() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>new</p>")]);
    let theirs = project(&b, db.path(), "web", &[("index.html", "<p>old</p>")]);
    // Older by its time too: with no last transfer to go by, a copy newer
    // there would be left as it is.
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let file = db.path().join("src/web/index.html");
    let f = std::fs::File::options().write(true).open(file).unwrap();
    f.set_modified(old).unwrap();
    a.act(Action::Star(web, true));
    wait(&a, "the first check", |s| {
        s.changes.checked.contains_key(&web)
    });

    push(&a, &b, web);
    wait(&a, "the check under the id the project took on", |s| {
        found(s, theirs) == Some(Found::Same)
    });
    let s = a.state();
    assert_eq!(s.me.watch.starred, vec![theirs]);
    assert!(!s.changes.checked.contains_key(&web));
}

#[test]
fn a_pull_by_the_other_computer_checks_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    a.act(Action::Star(web, true));
    push(&a, &b, web);
    wait(&a, "the check after the push", |s| {
        found(s, web) == Some(Found::Same)
    });
    let here = da.path().join("src/web/index.html");
    std::fs::write(here, "<p>hello from here</p>").unwrap();
    a.act(Action::CheckChanges(Some(web)));
    let one_here = Found::Newer(Newer {
        here: 1,
        there: 0,
        description: None,
    });
    wait(&a, "the change here", |s| {
        found(s, web).as_ref() == Some(&one_here)
    });

    b.act(Action::Prepare(TransferRequest {
        peer: a.state().me.id,
        project: web,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    }));
    wait(&b, "the pull's preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    b.act(Action::Execute);
    wait(&a, "the check after the other computer pulled", |s| {
        found(s, web) == Some(Found::Same)
    });
}
