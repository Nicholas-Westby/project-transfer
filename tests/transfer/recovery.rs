use crate::support::*;
use project_transfer::recovery::Preferences;
use std::fs;

#[tokio::test]
async fn only_the_receiver_keeps_earlier_files_including_contents_of_removed_folders() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "note", "v1");
    write(&src, "old/doc", "old doc");
    write(&src, "page", "file");
    write(&src, "tree/one", "leaf");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let there = b.dev().join("app");
    push(&a, &b, p.id, false).await;
    let local = &a.shared.store.recovery;
    let remote = &b.shared.store.recovery;
    assert!(remote.list().unwrap().versions.is_empty());
    write(&src, "note", "next version");
    fs::remove_dir_all(src.join("old")).unwrap();
    write(&there, "old/bin/library", "ignored but at risk");
    fs::remove_file(src.join("page")).unwrap();
    write(&src, "page/child", "child");
    fs::remove_dir_all(src.join("tree")).unwrap();
    write(&src, "tree", "changed kind");
    let (_, s) = push(&a, &b, p.id, false).await;
    assert!(s.failures.is_empty(), "{s:?}");
    assert!(local.list().unwrap().versions.is_empty());
    let versions = remote.list().unwrap().versions;
    let path = |name: &str| versions.iter().find(|v| v.rel == name).unwrap();
    assert_eq!(versions.len(), 5, "{versions:?}");
    assert!(path("old/doc").removed);
    assert!(path("old/bin/library").removed);
    assert!(!path("page").removed);
    assert!(!path("tree/one").removed);
    assert!(!path("note").removed);
    assert_eq!(path("note").project, "Garden");
    write(&there, "note", "from the other side in a pull");
    pull(&a, &b, p.id).await;
    assert_eq!(local.list().unwrap().versions[0].rel, "note");
    assert_eq!(remote.list().unwrap().versions.len(), 5);

    remote
        .configure(Preferences {
            enabled: false,
            ..Default::default()
        })
        .unwrap();
    write(&src, "note", "another edit");
    push(&a, &b, p.id, true).await;
    assert_eq!(read(&there, "note"), "another edit");
    assert_eq!(remote.list().unwrap().versions.len(), 5);
}

#[tokio::test]
async fn recovery_failure_leaves_the_old_file_in_place() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "note", "old");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    fs::write(b.shared.store.root().join("recovery"), "not a directory").unwrap();
    write(&src, "note", "new version");
    let (_, s) = push(&a, &b, p.id, false).await;
    assert_eq!(s.failures.len(), 1);
    assert_eq!(read(&b.dev(), "app/note"), "old");
}

#[tokio::test]
async fn a_folder_that_goes_is_named_while_its_files_are_kept() {
    use project_transfer::model::Direction;
    use project_transfer::transfer::{self, Progress};
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "note", "stays");
    write(&src, "old/doc", "old doc");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    fs::remove_dir_all(src.join("old")).unwrap();
    let mut conn = a.open(&b).await;
    let req = a.request(&b, p.id, Direction::Push).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    transfer::execute(&mut conn, &a.shared, preview, tx, Default::default())
        .await
        .unwrap();
    let mut in_hand = Vec::new();
    while let Ok(p) = rx.try_recv() {
        if let Progress::File { rel, .. } = p {
            in_hand.push(rel);
        }
    }
    // Nothing was sent, so the window would otherwise show nothing at all.
    assert_eq!(in_hand, ["old"]);
    assert_eq!(b.shared.store.recovery.list().unwrap().versions.len(), 1);
}
