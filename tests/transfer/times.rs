//! Times on a disk that doesn't keep every one: FAT has one for every other
//! second, HFS+ for each second and exFAT for each hundredth of one.

use crate::support::*;
use project_transfer::protocol::{Request, Response};
use project_transfer::transfer::check::{Known, check_listed};

const SAVED: i64 = 1_700_000_001_237;

/// Set right, it would be as it was once more, after every transfer.
#[tokio::test]
async fn a_time_as_its_disk_can_hold_it_is_left_alone() {
    let (a, b) = pair_full().await;
    let here = a.project_dir("app").join("plan.md");
    write(&a.project_dir("app"), "plan.md", "one");
    set_mtime(&here, SAVED);
    let p = a
        .add_project("Garden", &[("app", &a.project_dir("app"))])
        .await;
    push(&a, &b, p.id, false).await;
    let there = b.dev().join("app/plan.md");
    let rounded = [SAVED - 1_237, SAVED + 763, SAVED - 237, SAVED - 7];
    for held in rounded {
        set_mtime(&there, held);
        let (preview, _) = push(&a, &b, p.id, false).await;
        assert_eq!(preview.folders[0].plan.changes, [], "{held}");
        assert_eq!(mtime(&there), held);
        // The other way it would take away what this disk kept.
        pull(&a, &b, p.id).await;
        assert_eq!(mtime(&here), SAVED);
    }
    for other in [SAVED - 3_237, SAVED - 1_238, SAVED - 6] {
        set_mtime(&there, other);
        push(&a, &b, p.id, false).await;
        assert_eq!(mtime(&there), SAVED, "{other}");
    }
}

/// Both hold it, each by its own time. So once it changes on one computer, it
/// is known to have changed on that one alone.
#[tokio::test]
async fn a_file_with_such_a_time_changes_on_one_computer_alone() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    for name in ["plan.md", "notes.md"] {
        write(&src, name, "one");
        set_mtime(&src.join(name), SAVED);
    }
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    set_mtime(&b.dev().join("app/plan.md"), SAVED - 237);
    write(&src, "notes.md", "later");
    push(&a, &b, p.id, false).await;
    write(&src, "plan.md", "two!");
    let mut conn = a.open(&b).await;
    let Ok(Response::Status { projects, .. }) = conn.request(&Request::Status).await else {
        panic!("no status")
    };
    let mut known = Known::default();
    let found = check_listed(&mut conn, &a.shared, p.id, &projects, &mut known).await;
    let (_, list) = found.unwrap();
    assert_eq!((list.here.len(), list.both.len()), (1, 0));
}

/// What was saved within the time that the disk rounds still goes.
#[tokio::test]
async fn a_file_saved_within_that_time_goes() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "plan.md", "one");
    set_mtime(&src.join("plan.md"), SAVED);
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    let there = b.dev().join("app");
    set_mtime(&there.join("plan.md"), SAVED - 237);
    write(&src, "plan.md", "two");
    set_mtime(&src.join("plan.md"), SAVED + 100);
    push(&a, &b, p.id, false).await;
    assert_eq!(read(&there, "plan.md"), "two");
}
