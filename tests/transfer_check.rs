//! Checks for changes between two paired instances on 127.0.0.1: what one
//! finds, counted as Sync counts, and that it changes nothing.

mod support;

use project_transfer::model::{Description, Project};
use project_transfer::protocol::{Request, Response};
use project_transfer::transfer::check::{self, Found, Known, Newer, Side};
use support::*;

/// What a check of `project` from A finds on B, with what earlier checks
/// learned.
async fn check(a: &Instance, b: &Instance, project: uuid::Uuid, known: &mut Known) -> Found {
    try_check(a, b, project, known).await.unwrap()
}

async fn try_check(
    a: &Instance,
    b: &Instance,
    project: uuid::Uuid,
    known: &mut Known,
) -> anyhow::Result<Found> {
    let mut conn = a.open(b).await;
    let theirs = match conn.request(&Request::Status).await.unwrap() {
        Response::Status { projects, .. } => projects,
        other => panic!("no status: {other:?}"),
    };
    check::check(&mut conn, &a.shared, project, &theirs, known).await
}

fn newer(here: u64, there: u64, description: Option<Side>) -> Found {
    Found::Newer(Newer {
        here,
        there,
        description,
    })
}

/// A's project `Garden` with `a.txt`, `b.txt` and `c.txt`, pushed to B so
/// both have the same files and the push is A's last transfer.
async fn pushed() -> (Instance, Instance, Project, i64) {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    for name in ["a.txt", "b.txt", "c.txt"] {
        write(&src, name, "first");
        set_mtime(&src.join(name), 1_000_000);
    }
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    let at = a.project(p.id).await.unwrap().last_transfer.unwrap().at_ms;
    (a, b, p, at)
}

#[tokio::test]
async fn a_project_the_other_computer_lacks_counts_what_a_push_sends() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    for name in ["a.txt", "b.txt", "c.txt"] {
        write(&src, name, "first");
    }
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let found = check(&a, &b, p.id, &mut Known::default()).await;
    assert_eq!(found, Found::NotThere { files: 3 });
    assert!(b.project(p.id).await.is_none());
}

#[tokio::test]
async fn files_changed_on_either_side_are_counted_as_sync_counts_them() {
    let (a, b, p, at) = pushed().await;
    let mut known = Known::default();
    assert_eq!(check(&a, &b, p.id, &mut known).await, Found::Same);

    let (here, there) = (a.project_dir("app"), b.dev().join("app"));
    write(&here, "a.txt", "changed here");
    set_mtime(&here.join("a.txt"), at + 60_000);
    write(&here, "d.txt", "new here");
    write(&there, "c.txt", "changed there");
    set_mtime(&there.join("c.txt"), at + 120_000);
    std::fs::remove_file(there.join("b.txt")).unwrap();
    let before = (tree(&here), tree(&there));
    assert_eq!(check(&a, &b, p.id, &mut known).await, newer(2, 2, None));
    // A look, not a transfer.
    assert_eq!((tree(&here), tree(&there)), before);
    let after = a.project(p.id).await.unwrap().last_transfer.unwrap();
    assert_eq!(after.at_ms, at);
}

#[tokio::test]
async fn a_file_touched_with_the_same_content_is_no_change() {
    let (a, b, p, at) = pushed().await;
    let here = a.project_dir("app");
    // A tool rewrote it as it was.
    write(&here, "a.txt", "first");
    set_mtime(&here.join("a.txt"), at + 60_000);
    let mut known = Known::default();
    assert_eq!(check(&a, &b, p.id, &mut known).await, Found::Same);
    // What hashing found holds while neither copy changes size or time, so
    // the next check doesn't hash it again: a rewrite that keeps both goes
    // unseen, where a check that knows nothing hashes and sees it.
    write(&here, "a.txt", "fresh");
    set_mtime(&here.join("a.txt"), at + 60_000);
    assert_eq!(check(&a, &b, p.id, &mut known).await, Found::Same);
    let anew = check(&a, &b, p.id, &mut Known::default()).await;
    assert_eq!(anew, newer(1, 0, None));
    // A new time is seen at once.
    set_mtime(&here.join("a.txt"), at + 90_000);
    assert_eq!(check(&a, &b, p.id, &mut known).await, newer(1, 0, None));
}

#[tokio::test]
async fn a_folder_gone_from_this_computer_is_said_rather_than_counted() {
    // Counted, its files would read as changed there, and a pull put them
    // back where a drive may only be unplugged.
    let (a, b, p, _) = pushed().await;
    let here = a.project_dir("app");
    std::fs::remove_dir_all(&here).unwrap();
    let e = try_check(&a, &b, p.id, &mut Known::default())
        .await
        .unwrap_err();
    let gone = format!("app isn't at {} on this computer any more", here.display());
    assert!(format!("{e:#}").contains(&gone), "{e:#}");
}

#[tokio::test]
async fn a_description_edited_on_one_side_says_which() {
    let (a, b, p, _) = pushed().await;
    let mut there = b.project(p.id).await.unwrap();
    there.description = Description {
        text: "Plans the beds.".into(),
        at_ms: there.description.at_ms + 1_000,
    };
    b.put_project(there).await;
    let found = check(&a, &b, p.id, &mut Known::default()).await;
    assert_eq!(found, newer(0, 0, Some(Side::There)));

    let mut here = a.project(p.id).await.unwrap();
    here.description = Description {
        text: "Plans the beds and paths.".into(),
        at_ms: here.description.at_ms + 5_000,
    };
    a.put_project(here).await;
    let found = check(&a, &b, p.id, &mut Known::default()).await;
    assert_eq!(found, newer(0, 0, Some(Side::Here)));
}
