//! Adding to the ignore list from a batch's preview, between two app cores
//! on 127.0.0.1: every project of the batch is compared again.

mod core_support;

use core_support::batch::*;
use core_support::wait;
use project_transfer::core::{Action, Batch, BatchItem, BatchStep, TransferState};
use project_transfer::manifest::Change;
use project_transfer::model::{Direction, TransferKind};
use std::fs::File;
use std::time::{Duration, UNIX_EPOCH};

/// Whether the item's preview adds anything under `exports`.
fn adds_exports(i: &BatchItem) -> bool {
    let Some(p) = i.preview.as_deref() else {
        return false;
    };
    let mut changes = p.folders.iter().flat_map(|f| &f.plan.changes);
    changes.any(|c| matches!(c, Change::Add(e) if e.rel.starts_with("exports")))
}

/// The batch, once compared, if `f` holds for it.
fn ready_and(s: &TransferState, f: impl Fn(&Batch) -> bool) -> bool {
    matches!(s, TransferState::Batch(b) if b.step == BatchStep::Ready && f(b))
}

#[test]
fn adding_a_pattern_compares_the_whole_batch_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(
        &a,
        da.path(),
        "web",
        &[("index.html", "<p>hi</p>"), ("exports/plot.svg", "<svg/>")],
    );
    let api = project(
        &a,
        da.path(),
        "api",
        &[("main.rs", "fn main() {}"), ("exports/rows.csv", "1,2")],
    );
    ask(&a, &b, TransferKind::Push, vec![web, api]);
    let first = compared(&a);
    assert!(first.items.iter().all(adds_exports), "{first:?}");

    a.act(Action::AddIgnore {
        project: Some(web),
        pattern: "/exports/".into(),
        alongside: None,
    });
    wait(&a, "only the web project leaves out exports", |s| {
        ready_and(&s.transfer, |b| {
            b.items.iter().any(|i| i.project == web && !adds_exports(i))
                && b.items.iter().any(|i| i.project == api && adds_exports(i))
        })
    });

    a.act(Action::AddIgnore {
        project: None,
        pattern: "/exports/".into(),
        alongside: None,
    });
    wait(&a, "the batch compared again without the exports", |s| {
        ready_and(&s.transfer, |b| !b.items.iter().any(adds_exports))
    });
    a.act(Action::Execute);
    finished(&a);
    let dev = db.path().join("Dev");
    assert_eq!(read(&dev.join("web/index.html")), "<p>hi</p>");
    assert_eq!(read(&dev.join("api/main.rs")), "fn main() {}");
    assert!(!dev.join("web/exports").exists());
    assert!(!dev.join("api/exports").exists());
}

#[test]
fn a_synced_project_that_turns_around_says_so() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let first = [
        ("exports/one.svg", "first"),
        ("exports/two.svg", "first"),
        ("main.rs", "first"),
    ];
    let garden = project(&a, da.path(), "garden", &first);
    let notes = project(&a, da.path(), "notes", &[("todo.md", "- seeds")]);
    // Old enough that every later write is newer.
    let here = da.path().join("src/garden");
    let old = UNIX_EPOCH + Duration::from_secs(1_000);
    for (rel, _) in first {
        let file = File::options().write(true).open(here.join(rel)).unwrap();
        file.set_modified(old).unwrap();
    }
    ask(&a, &b, TransferKind::Push, vec![garden]);
    compared(&a);
    a.act(Action::Execute);
    finished(&a);
    a.act(Action::DismissTransfer);
    // Two newer changes here, one on B.
    for rel in ["exports/one.svg", "exports/two.svg"] {
        std::fs::write(here.join(rel), "changed here").unwrap();
    }
    std::fs::write(db.path().join("Dev/garden/main.rs"), "changed there").unwrap();

    let way = |b: &Batch, i: usize| b.items[i].preview.as_ref().map(|p| p.request.direction);
    ask(&a, &b, TransferKind::Sync, vec![garden, notes]);
    let pushes = compared(&a);
    assert_eq!(way(&pushes, 0), Some(Direction::Push), "{pushes:?}");
    a.act(Action::AddIgnore {
        project: None,
        pattern: "/exports/".into(),
        alongside: None,
    });
    wait(&a, "garden to pull instead", |s| {
        ready_and(&s.transfer, |b| way(b, 0) == Some(Direction::Pull))
    });
    let again = batch(&a);
    let warnings = |i: usize| again.items[i].preview.as_ref().unwrap().warnings.clone();
    let turned = warnings(0);
    let says = |w: &String| w.starts_with("Sync now pulls instead of pushing");
    assert!(turned.first().is_some_and(says), "{turned:?}");
    // notes still pushes, as it did.
    assert_eq!(way(&again, 1), Some(Direction::Push));
    assert!(warnings(1).is_empty(), "{:?}", warnings(1));
}
