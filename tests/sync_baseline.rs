//! Sync tells which computer changed, added or removed a file from what
//! both held when their last transfer ended, not from either one's clock:
//! files often keep times from before they arrived, and the two clocks
//! need not agree.

mod support;

use project_transfer::model::{Baselines, Direction, Project};
use project_transfer::transfer::sync_count::SyncChoice;
use project_transfer::transfer::{self, Preview};
use support::*;

/// A sync from A to B of `project`, as the Sync button asks for it.
async fn sync_preview(a: &Instance, b: &Instance, project: uuid::Uuid) -> (Preview, SyncChoice) {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, Direction::Push).await;
    transfer::prepare_sync(&mut conn, &a.shared, req)
        .await
        .unwrap()
}

/// A's project `Garden` with only `notes.md`, pushed to B.
async fn one_file_pushed() -> (Instance, Instance, Project) {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "notes.md", "first");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    (a, b, p)
}

#[tokio::test]
async fn files_made_there_with_old_times_count_for_there() {
    let (a, b, p) = one_file_pushed().await;
    let there = b.dev().join("app");
    // Unpacked or copied, they keep the times they had long before the push.
    for n in 0..300 {
        let rel = format!("vendor/pkg{}/f{n}.py", n % 30);
        write(&there, &rel, "# unpacked");
        set_mtime(&there.join(&rel), 1_500_000_000_000);
    }
    write(&there, "notes.md", "second, longer");
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.there), (0, 301));
    assert_eq!(choice.direction, Direction::Pull);
    assert_eq!(preview.counts().removed_files, 0);
}

#[tokio::test]
async fn a_clock_running_behind_there_does_not_turn_a_sync_around() {
    let (a, b, p) = one_file_pushed().await;
    let there = b.dev().join("app");
    // Everything made there after the push carries a time from before it.
    let behind = transfer::projects::now_ms() - 600_000;
    for n in 0..20 {
        let rel = format!("src/f{n}.rs");
        write(&there, &rel, "// new");
        set_mtime(&there.join(&rel), behind);
    }
    write(&there, "notes.md", "second, longer");
    set_mtime(&there.join("notes.md"), behind);
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.there), (0, 21));
    assert_eq!(choice.direction, Direction::Pull);
    assert_eq!(preview.counts().removed_files, 0);
}

/// A pushed, then B pushed back what it added, so B keeps the baseline of
/// the last transfer; A asks for it rather than use its own older one.
#[tokio::test]
async fn a_removal_here_counts_when_the_other_computer_started_the_last_transfer() {
    let (a, b, p) = one_file_pushed().await;
    write(&b.dev().join("app"), "added.md", "made there");
    push(&b, &a, p.id, false).await;
    std::fs::remove_file(a.project_dir("app").join("added.md")).unwrap();
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.removed_here), (1, 1));
    assert_eq!(choice.direction, Direction::Push);
    assert_eq!(preview.counts().removed_files, 1);
}

#[tokio::test]
async fn a_removal_in_a_second_folder_counts() {
    let (a, b) = pair_full().await;
    let (app, docs) = (a.project_dir("app"), a.project_dir("docs"));
    write(&app, "main.rs", "fn main() {}");
    write(&docs, "guide.md", "read me");
    write(&docs, "old.md", "out of date");
    let p = a
        .add_project("Garden", &[("app", &app), ("docs", &docs)])
        .await;
    push(&a, &b, p.id, false).await;
    std::fs::remove_file(docs.join("old.md")).unwrap();
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.removed_here), (1, 1));
    assert_eq!(choice.direction, Direction::Push);
    assert_eq!(preview.counts().removed_files, 1);
}

/// A's project `Garden` pushed to B, then `old.md` removed on A.
async fn removed_here_after_a_push() -> (Instance, Instance, Project) {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "notes.md", "first");
    write(&src, "old.md", "out of date");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    std::fs::remove_file(src.join("old.md")).unwrap();
    (a, b, p)
}

/// A record from before baselines, or one whose baseline was replaced,
/// can't tell a removal from a new file, so the file counts as new.
#[tokio::test]
async fn without_the_last_transfers_baseline_a_removal_counts_as_new() {
    let (a, b, p) = removed_here_after_a_push().await;
    // The kept baseline now belongs to another transfer than the record.
    let mut mine = a.project(p.id).await.unwrap();
    mine.last_transfer.as_mut().unwrap().at_ms += 1;
    a.put_project(mine).await;
    let (_, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.there, choice.tally.removed_here), (1, 0));
    assert_eq!(choice.tally.unrecorded, 1);
    assert_eq!(choice.direction, Direction::Pull);
}

/// A baseline file that can't be read doesn't stop a sync.
#[tokio::test]
async fn an_unreadable_baseline_counts_a_removal_as_new() {
    let (a, b, p) = removed_here_after_a_push().await;
    let kept = a.shared.store.root().join("baselines");
    let kept = kept.join(format!("{}/{}.json", p.id, b.id().await));
    assert!(kept.is_file());
    std::fs::write(kept, "{ not json").unwrap();
    let (_, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.there, choice.tally.unrecorded), (1, 1));
}

/// A file the last push could not read never reached B, so B didn't
/// remove it: the sync sends it again instead of removing it here.
#[tokio::test]
async fn a_file_that_failed_to_travel_is_sent_again() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "notes.md", "first");
    write(&src, "draft.md", "away while the push ran");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let mut conn = a.open(&b).await;
    let req = a.request(&b, p.id, Direction::Push).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    // Moved away after the preview, and back as it was after the push.
    let aside = a.root().join("draft.md");
    std::fs::rename(src.join("draft.md"), &aside).unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let summary = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default())
        .await
        .unwrap();
    std::fs::rename(&aside, src.join("draft.md")).unwrap();
    assert_eq!(summary.failures.len(), 1, "{:?}", summary.failures);
    let (preview, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.removed_there), (1, 0));
    assert_eq!(choice.direction, Direction::Push);
    assert_eq!(preview.counts().added, 1);
}

/// The files of a folder that a transfer leaves out, as the drive it is on
/// was away, are as the transfer before left them.
#[tokio::test]
async fn a_folder_that_was_away_keeps_its_record() {
    let (a, b) = pair_full().await;
    let (app, docs) = (a.project_dir("app"), a.project_dir("docs"));
    write(&app, "main.rs", "fn main() {}");
    write(&docs, "guide.md", "read me");
    write(&docs, "old.md", "out of date");
    let p = a
        .add_project("Garden", &[("app", &app), ("docs", &docs)])
        .await;
    push(&a, &b, p.id, false).await;
    let away = a.root().join("drive");
    std::fs::rename(&docs, &away).unwrap();
    write(&app, "main.rs", "fn main() { run() }");
    push(&a, &b, p.id, false).await;
    std::fs::rename(&away, &docs).unwrap();
    std::fs::remove_file(docs.join("old.md")).unwrap();
    let (_, choice) = sync_preview(&a, &b, p.id).await;
    assert_eq!((choice.tally.here, choice.tally.removed_here), (1, 1));
    assert_eq!(choice.direction, Direction::Push);
}

/// A program went on writing to a file between the preview and its turn, so
/// what both hold of it is what went, not what the preview had.
#[tokio::test]
async fn a_file_that_grew_before_it_went_is_no_change_of_either() {
    for direction in [Direction::Push, Direction::Pull] {
        let (a, b, p) = one_file_pushed().await;
        let (here, there) = (a.project_dir("app"), b.dev().join("app"));
        let (from, to) = match direction {
            Direction::Push => (&here, &there),
            Direction::Pull => (&there, &here),
        };
        write(from, "notes.md", "first, second");
        let mut conn = a.open(&b).await;
        let req = a.request(&b, p.id, direction).await;
        let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
        write(from, "notes.md", "first, second, third");
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let ran = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default());
        assert_eq!(ran.await.unwrap().files, 1);
        // Changed on one of them alone, at a time that says it is older.
        write(to, "notes.md", "from the other one");
        set_mtime(&to.join("notes.md"), 1_500_000_000_000);
        let (_, choice) = sync_preview(&a, &b, p.id).await;
        let there_alone = direction == Direction::Push;
        let one = (u64::from(!there_alone), u64::from(there_alone));
        assert_eq!((choice.tally.here, choice.tally.there), one);
    }
}

/// Matched by name, the project takes the other computer's id, so nothing
/// reads what was kept under its old one.
#[tokio::test]
async fn a_project_matched_by_name_drops_what_it_kept_under_its_old_id() {
    let (a, b) = pair_full().await;
    let (here, there) = (a.project_dir("app"), b.project_dir("app"));
    write(&here, "a.txt", "made here");
    write(&there, "b.txt", "made on the other computer");
    let p = a.add_project("Garden", &[("app", &here)]).await;
    let theirs = b.add_project("Garden", &[("app", &there)]).await;
    let old = Baselines::none(b.id().await);
    a.shared.store.save_baselines(p.id, &old).unwrap();
    push(&a, &b, p.id, false).await;
    assert!(a.project(theirs.id).await.is_some(), "matched by name");
    let kept = |project| a.shared.store.load_baselines(project, old.peer).unwrap();
    assert_eq!(kept(p.id), None);
    assert!(kept(theirs.id).is_some());
}
