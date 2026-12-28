//! A transfer of chosen files alone, in a project of two folders where the
//! other computer has never had the second one.

use crate::support::ticks::transfer_with;
use crate::support::*;
use project_transfer::model::{Direction, Project};
use project_transfer::transfer::Preview;

/// `from`'s project, whose two folders have a file each.
async fn garden(from: &Instance) -> Project {
    let (app, docs) = (from.project_dir("app"), from.project_dir("docs"));
    write(&app, "a.txt", "a");
    write(&app, "b.txt", "b");
    write(&docs, "guide.md", "g");
    let folders = [("app", app.as_path()), ("docs", docs.as_path())];
    from.add_project("Garden", &folders).await
}

/// Leaves `a.txt` ticked alone, as the window does.
fn only_a(p: &mut Preview) {
    p.request.only_chosen = true;
    p.folders.iter_mut().for_each(|f| f.untick_all());
    p.folders[0].tick("a.txt");
}

/// Whether `on` has `a.txt` alone, and no place for the other folder.
async fn has_only_a(on: &Instance, project: &Project, preview: &Preview) {
    let there = on.project(project.id).await.unwrap();
    let place = |i: usize| {
        let id = project.folders[i].id;
        let f = there.folders.iter().find(|f| f.id == id);
        f.and_then(|f| f.local_path.clone())
    };
    let app = place(0).unwrap();
    assert_eq!(app.display().to_string(), preview.folders[0].dest_path);
    assert_eq!(read(&app, "a.txt"), "a");
    assert!(!app.join("b.txt").exists());
    assert_eq!(place(1), None, "nothing was ticked in it");
}

#[tokio::test]
async fn a_push_places_only_the_folder_with_a_ticked_file() {
    let (a, b) = pair_full().await;
    let p = garden(&a).await;
    let (preview, _) = transfer_with(&a, &b, p.id, Direction::Push, only_a).await;
    has_only_a(&b, &p, &preview).await;
    // The whole project still goes afterwards, each folder to its place.
    push(&a, &b, p.id, false).await;
    let docs = path_of(&b, p.id, p.folders[1].id).await.unwrap();
    assert_eq!(read(&docs, "guide.md"), "g");
}

#[tokio::test]
async fn a_pull_places_only_the_folder_with_a_ticked_file() {
    let (a, b) = pair_full().await;
    let p = garden(&b).await;
    let (preview, _) = transfer_with(&a, &b, p.id, Direction::Pull, only_a).await;
    has_only_a(&a, &p, &preview).await;
    pull(&a, &b, p.id).await;
    let docs = path_of(&a, p.id, p.folders[1].id).await.unwrap();
    assert_eq!(read(&docs, "guide.md"), "g");
}
