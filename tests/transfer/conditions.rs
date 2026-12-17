//! A conditional exclusion must agree on both sides of a mirror, even
//! when only one computer has the file that activates it.

use crate::support::*;
use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
use project_transfer::model::{Direction, ProjectId};
use project_transfer::protocol::{Request, Response};
use project_transfer::transfer::{
    self,
    check::{self, Found, Known},
};

async fn configure(a: &Instance, project: ProjectId) {
    let mut s = a.shared.settings.write().await;
    s.removed_default_ignores = vec!["bin/".into()];
    s.extra_ignores = vec!["*.tmp".into()];
    s.conditional_ignores = vec![Conditional::new("bin/", "*.csproj")];
    s.project_ignores.insert(
        project,
        ProjectIgnores {
            patterns: vec!["private/".into()],
            conditional: vec![Conditional::new("*.map", "package.json")],
        },
    );
}

#[tokio::test]
async fn conditional_rules_and_project_additions_reach_both_sides_and_every_folder() {
    let (a, b) = pair_full().await;
    let (app, docs) = (a.project_dir("app"), a.project_dir("docs"));
    for root in [&app, &docs] {
        for name in [
            "App.csproj",
            "bin/output",
            "tools/bin/script",
            "private/key",
            "a.tmp",
            "web/a.map",
            "web/package.json",
            "diagram.map",
        ] {
            write(root, name, "text");
        }
    }
    let p = a
        .add_project("Garden", &[("app", &app), ("docs", &docs)])
        .await;
    configure(&a, p.id).await;
    let (preview, _) = push(&a, &b, p.id, false).await;
    for f in &preview.folders {
        assert_eq!(&*f.ignored.dirs, ["bin", "private"]);
        assert_eq!(f.ignored.files, 2);
        let there = b.dev().join("Garden").join(&f.name);
        for gone in ["private/key", "bin/output", "a.tmp", "web/a.map"] {
            assert!(!there.join(gone).exists());
        }
        for kept in [
            "App.csproj",
            "tools/bin/script",
            "diagram.map",
            "web/package.json",
        ] {
            assert_eq!(read(&there, kept), "text");
        }
        write(&there, "private/other", "theirs");
        write(&there, "bin/other", "theirs");
    }
    let (back, _) = pull(&a, &b, p.id).await;
    assert!(back.files_match(), "{back:?}");
    assert!(!app.join("private/other").exists());
    assert_eq!(read(&docs, "bin/output"), "text");
    assert!(b.shared.settings.read().await.project_ignores.is_empty());

    let other = a.project_dir("other");
    write(&other, "private/key", "x");
    write(&other, "web/package.json", "x");
    write(&other, "web/a.map", "x");
    let q = a.add_project("Other", &[("other", &other)]).await;
    push(&a, &b, q.id, false).await;
    assert_eq!(read(&b.dev(), "other/private/key"), "x");
    assert_eq!(read(&b.dev(), "other/web/a.map"), "x");
}

#[tokio::test]
async fn a_marker_on_either_side_protects_the_other_copy_before_hashing_and_sync() {
    let (a, b) = pair_full().await;
    let app = a.project_dir("app");
    let p = a.add_project("Garden", &[("app", &app)]).await;
    write(&app, "main", "same");
    configure(&a, p.id).await;
    push(&a, &b, p.id, false).await;
    let there = b.dev().join("app");
    // Ignore the markers themselves too, so no manifest entry reveals them.
    a.shared
        .settings
        .write()
        .await
        .extra_ignores
        .extend(["*.csproj".into(), "package.json".into()]);
    write(&app, "App.csproj", "x");
    write(&there, "bin/precious", "theirs");
    write(&there, "package.json", "x");
    write(&app, "private.map", "mine");

    let mut conn = a.open(&b).await;
    let Response::Status { projects, .. } = conn.request(&Request::Status).await.unwrap() else {
        panic!()
    };
    let found = check::check(&mut conn, &a.shared, p.id, &projects, &mut Known::default())
        .await
        .unwrap();
    assert_eq!(found, Found::Same);
    let req = a.request(&b, p.id, Direction::Push).await;
    let (preview, choice) = transfer::prepare_sync(&mut conn, &a.shared, req.clone())
        .await
        .unwrap();
    assert!(preview.files_match());
    assert_eq!((choice.tally.here, choice.tally.there), (0, 0));
    let (pushed, _) = push(&a, &b, p.id, false).await;
    let (pulled, _) = pull(&a, &b, p.id).await;
    assert!(pushed.files_match() && pulled.files_match());
    assert_eq!(read(&there, "bin/precious"), "theirs");
    assert_eq!(read(&app, "private.map"), "mine");
    assert!(!there.join("private.map").exists());
    assert!(!app.join("bin").exists());

    let mut all = req;
    all.send_everything = true;
    let (preview, choice) = transfer::prepare_sync(&mut conn, &a.shared, all)
        .await
        .unwrap();
    assert_eq!((choice.tally.here, choice.tally.there), (0, 0));
    assert!(!preview.files_match());
    assert_eq!(preview.folders[0].baseline.len(), 1);
}
