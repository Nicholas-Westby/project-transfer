//! Names another computer chose arrive plain, whichever way they come: as
//! it says hello, in what it answers about its projects and in what it
//! pushes. Each computer's own names stay as its user typed them.

mod support;

use project_transfer::net::{Connection, pair_finish, pair_start};
use project_transfer::protocol::{Request, Response};
use support::*;

/// Reads `Studio Mac` once what turns text around, what shows nothing and
/// the line break are gone.
const STUDIO: &str = "Studio\u{202E} Mac\u{200B}\n";

async fn named(name: &str) -> Instance {
    let i = Instance::start(perms(true, true)).await;
    i.shared.settings.write().await.name = name.into();
    i
}

/// A pairs with B, as `pair_with` does, under the names they have now.
async fn pair(a: &Instance, b: &Instance) {
    let mut conn = Connection::open(b.addr, &a.shared).await.unwrap();
    let all = perms(true, true);
    let started = pair_start(&mut conn, &a.shared, all, all).await.unwrap();
    pair_finish(&mut conn, &a.shared, started, async { true }, || {})
        .await
        .unwrap();
    wait_for(|| b.shared.peers.try_read().is_ok_and(|p| !p.is_empty())).await;
}

#[tokio::test]
async fn each_computer_keeps_the_others_name_plain_and_its_own_as_typed() {
    let a = named(STUDIO).await;
    let b = named("\u{200B}\u{2066}").await;
    pair(&a, &b).await;
    let b_id = b.id().await;
    let start = &b_id.simple().to_string()[..8];
    let a_knows = a.shared.peers.read().await[0].name.clone();
    assert_eq!(a_knows, format!("Unnamed computer {start}"));
    assert_eq!(b.shared.peers.read().await[0].name, "Studio Mac");
    assert_eq!(a.shared.settings.read().await.name, STUDIO);
    // Asked again later, the answer's name is as plain.
    let conn = a.open(&b).await;
    assert_eq!(conn.peer_name(), format!("Unnamed computer {start}"));
}

/// A push of a project of two folders: the scan that previews it and the
/// push itself work out the same places there from the same plain names,
/// or the push would stop as the place had moved.
#[tokio::test]
async fn a_pushed_project_lands_under_plain_names_where_its_preview_said() {
    let (a, b) = pair_full().await;
    let (app, docs) = (a.project_dir("app"), a.project_dir("docs"));
    write(&app, "main.rs", "fn main() {}");
    write(&docs, "read.md", "hi");
    let folders = [
        ("a\u{2060}pp", app.as_path()),
        ("do\u{200B}cs", docs.as_path()),
    ];
    let mut p = a.add_project("Gar\u{200B}den\u{202E}", &folders).await;
    p.commands.push(command("Bu\u{200B}ild\n", 1, None));
    a.put_project(p.clone()).await;
    push(&a, &b, p.id, false).await;
    let theirs = b.project(p.id).await.unwrap();
    assert_eq!(theirs.name, "Garden");
    let names: Vec<&str> = theirs.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["app", "docs"]);
    let landed = theirs.folders[0].local_path.clone().unwrap();
    assert_eq!(landed, b.dev().join("Garden").join("app"));
    assert_eq!(read(&landed, "main.rs"), "fn main() {}");
    assert_eq!(theirs.commands[0].label, "Build");
    let mine = a.project(p.id).await.unwrap();
    assert_eq!(mine.name, "Gar\u{200B}den\u{202E}");
    assert_eq!(mine.commands[0].label, "Bu\u{200B}ild\n");
}

#[tokio::test]
async fn a_pulled_project_comes_in_under_plain_names() {
    let (a, b) = pair_full().await;
    let beds = b.project_dir("beds");
    write(&beds, "plan.txt", "x");
    let p = b
        .add_project("\u{202E}Orchard\u{FEFF}", &[("be\u{200B}ds", &beds)])
        .await;
    let mut conn = a.open(&b).await;
    let Response::Status { projects, .. } = conn.request(&Request::Status).await.unwrap() else {
        panic!("not a status");
    };
    assert_eq!(projects[0].name, "Orchard");
    conn.close().await;
    pull(&a, &b, p.id).await;
    let mine = a.project(p.id).await.unwrap();
    assert_eq!(mine.name, "Orchard");
    assert_eq!(mine.folders[0].name, "beds");
    let landed = mine.folders[0].local_path.clone().unwrap();
    assert_eq!(landed, a.dev().join("beds"));
    assert_eq!(read(&landed, "plan.txt"), "x");
}
