//! Macs and Windows PCs usually ignore case in names, and a name keeps the
//! case it was first written in: writing `README.md` over `readme.md`
//! changes the file but not its name. A name changed only in case still
//! reaches the other computer, so the next transfer finds nothing to do.

use crate::support::ticks::transfer_with;
use crate::support::*;
use project_transfer::model::{Direction, ProjectId};
use std::path::Path;

/// The names in `dir`, spelled as the disk holds them.
pub fn listed(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Whether the disk holding `dir` takes two names differing only by case
/// as one. Where it doesn't, both names are kept and there is nothing to test.
fn ignores_case(dir: &Path) -> bool {
    write(dir, "probe", "");
    let one = dir.join("PROBE").exists();
    std::fs::remove_file(dir.join("probe")).unwrap();
    one
}

fn fill(root: &Path) {
    write(root, "readme.md", "r");
    write(root, "Docs/Guide.md", "g");
}

fn rename_by_case(root: &Path) {
    std::fs::rename(root.join("readme.md"), root.join("README.md")).unwrap();
    std::fs::rename(root.join("Docs"), root.join("docs")).unwrap();
}

fn check(root: &Path) {
    assert_eq!(listed(root), ["README.md", "docs"]);
    assert_eq!(listed(&root.join("docs")), ["Guide.md"]);
}

async fn matched(a: &Instance, b: &Instance, project: ProjectId) -> bool {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, Direction::Push).await;
    let preview = project_transfer::transfer::prepare(&mut conn, &a.shared, req)
        .await
        .unwrap();
    preview.files_match()
}

#[tokio::test]
async fn a_push_renames_a_name_changed_only_in_case() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    if !ignores_case(&src) {
        return;
    }
    fill(&src);
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    rename_by_case(&src);
    let (_, summary) = push(&a, &b, p.id, false).await;
    assert!(summary.failures.is_empty(), "{:?}", summary.failures);
    check(&b.dev().join("app"));
    assert!(
        matched(&a, &b, p.id).await,
        "the next push has nothing to do"
    );
}

#[tokio::test]
async fn a_pull_renames_a_name_changed_only_in_case() {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("app");
    if !ignores_case(&theirs) {
        return;
    }
    fill(&theirs);
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    pull(&a, &b, p.id).await;
    rename_by_case(&theirs);
    let (_, summary) = pull(&a, &b, p.id).await;
    assert!(summary.failures.is_empty(), "{:?}", summary.failures);
    check(&a.dev().join("app"));
    assert!(
        matched(&a, &b, p.id).await,
        "the next push has nothing to do"
    );
}

/// Linux keeps names differing only by case apart, so a mirror between two
/// Linux computers carries both, and a name changed in case replaces the old.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_disk_that_tells_case_apart_gets_both_names() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    if ignores_case(&src) {
        return;
    }
    write(&src, "README.md", "upper");
    write(&src, "readme.md", "lower");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let (preview, summary) = push(&a, &b, p.id, false).await;
    assert!(preview.folders[0].skipped.is_empty(), "{preview:?}");
    assert!(summary.failures.is_empty(), "{:?}", summary.failures);
    let dest = b.dev().join("app");
    assert_eq!(listed(&dest), ["README.md", "readme.md"]);
    assert_eq!(read(&dest, "readme.md"), "lower");

    std::fs::remove_file(src.join("readme.md")).unwrap();
    std::fs::rename(src.join("README.md"), src.join("Readme.md")).unwrap();
    push(&a, &b, p.id, false).await;
    assert_eq!(listed(&dest), ["Readme.md"]);
}

/// The ignore list names what it leaves out as the other computer spells
/// the folder around it. A copy still spelled the old way lists those
/// paths until the transfer renames the folder, and they must not go then.
#[tokio::test]
async fn what_the_ignore_list_names_by_a_folders_new_spelling_stays() {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("app");
    if !ignores_case(&theirs) {
        return;
    }
    let ignore = |folder: &str| vec![format!("{folder}/raw/"), format!("{folder}/local.env")];
    a.shared.settings.write().await.extra_ignores = ignore("data");
    write(&theirs, "data/kept.csv", "k");
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    pull(&a, &b, p.id).await;
    let mine = a.dev().join("app");
    write(&mine, "data/raw/mine.bin", "made here");
    write(&mine, "data/local.env", "made here");
    write(&mine, "data/scratch.csv", "made here");

    std::fs::rename(theirs.join("data"), theirs.join("Data")).unwrap();
    a.shared.settings.write().await.extra_ignores = ignore("Data");
    // Every line, as a pull a program asks for takes them.
    let (_, summary) = transfer_with(&a, &b, p.id, Direction::Pull, ticks::tick_all).await;
    assert!(summary.failures.is_empty(), "{:?}", summary.failures);
    assert_eq!(listed(&mine), ["Data"]);
    // What no list names goes, as the other computer doesn't have it.
    assert_eq!(listed(&mine.join("Data")), ["kept.csv", "local.env", "raw"]);
    assert_eq!(read(&mine, "Data/raw/mine.bin"), "made here");
    assert_eq!(read(&mine, "Data/local.env"), "made here");
}

/// In a folder renamed only in case, a folder the other computer made a
/// link of: writing the link takes the folder away, so nothing in it has a
/// removal of its own, which could only fail.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_became_a_link_in_a_renamed_folder_is_replaced() {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("app");
    if !ignores_case(&theirs) {
        return;
    }
    write(&theirs, "data/current/a.txt", "a");
    write(&theirs, "data/v2/a.txt", "a2");
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    pull(&a, &b, p.id).await;
    std::fs::remove_dir_all(theirs.join("data/current")).unwrap();
    std::os::unix::fs::symlink("v2", theirs.join("data/current")).unwrap();
    std::fs::rename(theirs.join("data"), theirs.join("Data")).unwrap();

    let (preview, summary) = transfer_with(&a, &b, p.id, Direction::Pull, ticks::tick_all).await;
    assert!(summary.failures.is_empty(), "{:?}", summary.failures);
    // Told as replaced, as the same clash is where no folder was renamed.
    let replaced = &preview.folders[0].replaced;
    let told: Vec<&str> = replaced.iter().map(|r| r.rel.as_str()).collect();
    assert_eq!(told, ["data/current"]);
    let mine = a.dev().join("app");
    let link = std::fs::read_link(mine.join("Data/current")).unwrap();
    assert_eq!(link, Path::new("v2"));
    let (again, _) = pull(&a, &b, p.id).await;
    assert!(again.files_match(), "the next pull has nothing to do");
}
