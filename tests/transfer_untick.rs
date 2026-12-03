//! Lines unticked in a preview: what the transfer leaves as it is, what the
//! preview unticks by itself because the receiving computer has it newer,
//! and how the next transfer sees what was left.

mod support;

use project_transfer::model::{Direction, Project};
use project_transfer::transfer::sync_count::SyncChoice;
use project_transfer::transfer::{self, Preview};
use support::ticks::{transfer_with, untick};
use support::*;

/// A sync from A to B of `project`, as the Sync button asks for it.
async fn sync_preview(a: &Instance, b: &Instance, project: uuid::Uuid) -> (Preview, SyncChoice) {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, Direction::Push).await;
    transfer::prepare_sync(&mut conn, &a.shared, req)
        .await
        .unwrap()
}

/// B's vault with two notes, pulled to A, so A keeps what both held.
async fn vault_pulled() -> (Instance, Instance, Project) {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("vault");
    write(&theirs, "hand.md", "first");
    write(&theirs, "ai.md", "first");
    let p = b.add_project("Vault", &[("vault", &theirs)]).await;
    pull(&a, &b, p.id).await;
    (a, b, p)
}

#[tokio::test]
async fn a_pull_leaves_a_note_edited_here_since_as_it_is() {
    let (a, b, p) = vault_pulled().await;
    let (mine, theirs) = (a.dev().join("vault"), b.project_dir("vault"));
    write(&mine, "hand.md", "edited by hand");
    // An older time than the copy there: the last transfer, not the time,
    // says which side changed it.
    set_mtime(&mine.join("hand.md"), 1_000_000);
    write(&theirs, "ai.md", "rewritten");
    write(&theirs, "new.md", "added");

    let (preview, summary) = pull(&a, &b, p.id).await;
    let f = &preview.folders[0];
    assert!(f.newer.contains("hand.md") && f.is_unticked("hand.md"));
    assert!(!f.is_unticked("ai.md") && !f.is_unticked("new.md"));
    assert_eq!(read(&mine, "hand.md"), "edited by hand");
    assert_eq!(read(&mine, "ai.md"), "rewritten");
    assert_eq!(read(&mine, "new.md"), "added");
    assert_eq!((summary.files, summary.unticked), (2, 1));

    // The pull kept what both held of it, so the edit here is still the
    // change to send: a sync pushes it, with nothing unticked.
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!(choice.direction, Direction::Push);
    assert!(preview.folders[0].unticked.is_empty());
    assert_eq!(preview.counts().changed, 1);
}

#[tokio::test]
async fn an_unticked_removal_is_offered_again_next_time() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "keep.txt", "k");
    write(&src, "gone.txt", "g");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    std::fs::remove_file(src.join("gone.txt")).unwrap();

    let dest = b.dev().join("app");
    let (preview, summary) = transfer_with(&a, &b, p.id, Direction::Push, untick("gone.txt")).await;
    // Removed here, not changed there: nothing to protect, so ticked.
    assert!(!preview.folders[0].newer.contains("gone.txt"));
    assert_eq!((summary.removed, summary.unticked), (0, 1));
    assert_eq!(read(&dest, "gone.txt"), "g");

    let (preview, summary) = push(&a, &b, p.id, false).await;
    assert!(!preview.folders[0].is_unticked("gone.txt"));
    assert_eq!(summary.removed, 1);
    assert!(!dest.join("gone.txt").exists());
}

#[tokio::test]
async fn an_unticked_folder_leaves_everything_inside_it_out() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "keep.txt", "k");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    write(&src, "drafts/one.md", "1");
    write(&src, "drafts/deep/two.md", "2");
    write(&src, "drafts.md", "d");

    let (preview, summary) = transfer_with(&a, &b, p.id, Direction::Push, untick("drafts")).await;
    let dest = b.dev().join("app");
    assert!(!dest.join("drafts").exists());
    assert_eq!(read(&dest, "drafts.md"), "d");
    // The folder, the one inside it and their two files.
    assert_eq!((preview.counts().unticked, summary.unticked), (4, 4));
}

#[tokio::test]
async fn without_a_last_transfer_only_a_later_time_leaves_a_file_unticked() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("garden-planner");
    write(&src, "beds.txt", "here");
    set_mtime(&src.join("beds.txt"), 1_000_000);
    write(&src, "plants.txt", "here");
    let mine = a
        .add_project("Garden Planner", &[("garden-planner", &src)])
        .await;
    // Made there on its own: neither computer kept a record with the other.
    let theirs = b.dev().join("garden-planner");
    write(&theirs, "beds.txt", "there, later");
    write(&theirs, "plants.txt", "there, earlier");
    set_mtime(&theirs.join("plants.txt"), 1_000_000);
    write(&theirs, "only-there.txt", "t");
    b.add_project("garden planner", &[("garden-planner", &theirs)])
        .await;

    let (preview, _) = push(&a, &b, mine.id, false).await;
    let f = &preview.folders[0];
    assert_eq!(f.newer.iter().collect::<Vec<_>>(), ["beds.txt"]);
    assert_eq!(read(&theirs, "beds.txt"), "there, later");
    assert_eq!(read(&theirs, "plants.txt"), "here");
    // Nothing says whether it is new there or left over, so the mirror
    // removes it as it always has.
    assert!(!theirs.join("only-there.txt").exists());
}
