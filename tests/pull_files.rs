//! Pull files, the built-in remote command: a computer ticked for it
//! copies that project's files from the computer that keeps them, and is
//! given nothing else.

mod support;

use project_transfer::model::{Direction, Folder, Project};
use project_transfer::remote_commands::{allow, pull_files};
use project_transfer::transfer;
use support::*;

/// Garden on `host`, with a command of its own, which `asker` may pull
/// the files of through the built-in one.
async fn garden(host: &Instance, asker: &Instance) -> Project {
    let src = host.project_dir("garden");
    write(&src, "plan.txt", "beds");
    write(&src, "data/fetched.csv", "1,2,3");
    let mut p = host.add_project("Garden", &[("garden", &src)]).await;
    p.commands = vec![
        command("Build", 5, None),
        pull_files(&[asker.id().await], 10),
    ];
    host.put_project(p.clone()).await;
    p
}

/// Why `a` can't prepare a transfer of `project` with `b`.
async fn refused(a: &Instance, b: &Instance, project: uuid::Uuid, d: Direction) -> String {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, d).await;
    let e = transfer::prepare(&mut conn, &a.shared, req).await;
    format!("{:#}", e.expect_err("the transfer should be refused"))
}

#[tokio::test]
async fn a_ticked_computer_pulls_the_files_with_no_other_permission() {
    // The host lets the sandbox neither push nor pull.
    let (sandbox, host) = pair_with(perms(false, false)).await;
    let p = garden(&host, &sandbox).await;
    let (preview, summary) = pull(&sandbox, &host, p.id).await;
    assert!(preview.files_only);
    assert_eq!((summary.files, summary.failures.len()), (2, 0));
    let here = sandbox.project(p.id).await.unwrap();
    let root = here.folders[0].local_path.clone().unwrap();
    assert_eq!(read(&root, "plan.txt"), "beds");
    assert_eq!(read(&root, "data/fetched.csv"), "1,2,3");
    // Files are what it may have: no command came along.
    assert!(here.commands.is_empty(), "{:?}", here.commands);
    // The host notes who took them.
    let there = host.project(p.id).await.unwrap();
    let last = there.last_transfer.unwrap();
    assert_eq!((last.peer, last.by_peer), (sandbox.id().await, true));
    assert_eq!(there.commands, p.commands);

    // What the host fetched since comes with the next pull.
    write(&host.project_dir("garden"), "data/more.csv", "4,5,6");
    let (_, summary) = pull(&sandbox, &host, p.id).await;
    assert_eq!(summary.files, 1);
    assert_eq!(read(&root, "data/more.csv"), "4,5,6");
}

#[tokio::test]
async fn nothing_else_is_within_reach() {
    let (sandbox, host) = pair_with(perms(false, false)).await;
    let p = garden(&host, &sandbox).await;
    let tides_dir = host.project_dir("tides");
    write(&tides_dir, "secret.txt", "s3cret");
    let tides = host.add_project("Tides", &[("tides", &tides_dir)]).await;
    let name = host.shared.settings.read().await.name.clone();

    let why = refused(&sandbox, &host, tides.id, Direction::Pull).await;
    assert!(
        why.contains(&format!("{name} doesn't let this computer pull from it")),
        "{why}"
    );
    // Pulling its files is not leave to send any.
    let (_, _) = pull(&sandbox, &host, p.id).await;
    let why = refused(&sandbox, &host, p.id, Direction::Push).await;
    assert!(
        why.contains(&format!("{name} doesn't let this computer push to it")),
        "{why}"
    );
    assert!(sandbox.project(tides.id).await.is_none());
}

#[tokio::test]
async fn a_project_of_the_same_name_made_here_takes_the_files() {
    let (sandbox, host) = pair_with(perms(false, false)).await;
    let p = garden(&host, &sandbox).await;
    let mine_dir = sandbox.project_dir("garden");
    write(&mine_dir, "notes.txt", "mine");
    let mine = sandbox
        .add_project("garden", &[("garden", &mine_dir)])
        .await;
    let (preview, summary) = pull(&sandbox, &host, mine.id).await;
    assert!(preview.link.is_some() && preview.files_only);
    assert_eq!(summary.files, 2);
    assert_eq!(read(&mine_dir, "data/fetched.csv"), "1,2,3");
    // It is the host's project now, in the folder it had here.
    let here = sandbox.project(p.id).await.unwrap();
    assert_eq!(here.folders[0].local_path.as_deref(), Some(&*mine_dir));
}

#[tokio::test]
async fn unticking_the_computer_ends_the_pulls() {
    let (sandbox, host) = pair_with(perms(false, false)).await;
    let mut p = garden(&host, &sandbox).await;
    pull(&sandbox, &host, p.id).await;
    allow(&mut p.commands[1], &[], 20);
    host.put_project(p.clone()).await;
    let why = refused(&sandbox, &host, p.id, Direction::Pull).await;
    assert!(
        why.contains("doesn't let this computer pull from it"),
        "{why}"
    );
}

#[tokio::test]
async fn a_computer_that_may_push_cannot_have_other_folders_pulled() {
    // The sandbox may push to the host, and pull only Garden's files.
    let (sandbox, host) = pair_with(perms(true, false)).await;
    let p = garden(&host, &sandbox).await;
    let kept = host.project_dir("garden");
    let private = host.home_dir("private");
    write(&private, "key.txt", "s3cret");
    let name = host.shared.settings.read().await.name.clone();
    let said = format!("{name} lets other computers pull the files of `Garden`");

    // Not by moving the project's folder there.
    let folder = p.folders[0].id;
    let moved = set_peer_path(&sandbox, &host, p.id, folder, "~/private").await;
    let why = format!("{:#}", moved.unwrap_err());
    assert!(why.contains(&said), "{why}");
    assert_eq!(path_of(&host, p.id, folder).await, Some(kept.clone()));

    // Nor by adding a folder, which the host would place by its name and
    // by where the sandbox keeps it under its own home.
    pull(&sandbox, &host, p.id).await;
    let mut mine = sandbox.project(p.id).await.unwrap();
    let extra = sandbox.home_dir("private");
    write(&extra, "from-sandbox.txt", "x");
    mine.folders.push(Folder {
        id: uuid::Uuid::new_v4(),
        name: "private".into(),
        local_path: Some(extra),
    });
    sandbox.put_project(mine.clone()).await;
    let why = format!("{:#}", sync(&sandbox, &host, p.id).await.unwrap_err());
    assert!(why.contains(&said), "{why}");
    let why = refused_push(&sandbox, &host, p.id).await;
    assert!(why.contains(&said), "{why}");
    let there = host.project(p.id).await.unwrap();
    assert_eq!(there.folders.len(), 1);
    assert_eq!(read(&private, "key.txt"), "s3cret");
}

/// Why a push of `project` from `a` to `b` stops once it runs.
async fn refused_push(a: &Instance, b: &Instance, project: uuid::Uuid) -> String {
    let mut conn = a.open(b).await;
    let req = a.request(b, project, Direction::Push).await;
    let preview = match transfer::prepare(&mut conn, &a.shared, req).await {
        Ok(p) => p,
        Err(e) => return format!("{e:#}"),
    };
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let ran = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default()).await;
    match ran {
        Err(e) => format!("{e:#}"),
        // Each folder that could not start says why.
        Ok(summary) => summary
            .failures
            .iter()
            .map(|f| f.why.clone())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

#[tokio::test]
async fn a_pull_with_leave_to_pull_still_brings_the_commands() {
    let (sandbox, host) = pair_full().await;
    let p = garden(&host, &sandbox).await;
    let (preview, _) = pull(&sandbox, &host, p.id).await;
    assert!(!preview.files_only);
    let here = sandbox.project(p.id).await.unwrap();
    let live: Vec<&str> = here
        .commands
        .iter()
        .filter(|c| !c.deleted)
        .map(|c| c.label.as_str())
        .collect();
    assert_eq!(live, ["Build"]);
}

/// What the host's own user takes in from another computer comes with a
/// place that computer hints at. Used, the hint would have the host hand
/// over whichever folder under home the other computer named.
#[tokio::test]
async fn a_folder_the_host_takes_in_waits_for_its_user_to_place_it() {
    let (sandbox, host) = pair_with(perms(false, false)).await;
    let p = garden(&host, &sandbox).await;
    let private = host.home_dir("private");
    write(&private, "key.txt", "s3cret");
    pull(&sandbox, &host, p.id).await;
    // The sandbox adds a folder, kept where the host has its private one.
    let mut mine = sandbox.project(p.id).await.unwrap();
    let bait = sandbox.home_dir("private");
    write(&bait, "bait.txt", "x");
    let added = uuid::Uuid::new_v4();
    mine.folders.push(Folder {
        id: added,
        name: "private".into(),
        local_path: Some(bait.clone()),
    });
    sandbox.put_project(mine).await;

    // The host's user pulls from it: the folder is left out.
    let mut conn = host.open(&sandbox).await;
    let req = host.request(&sandbox, p.id, Direction::Pull).await;
    let preview = transfer::prepare(&mut conn, &host.shared, req)
        .await
        .unwrap();
    let out: Vec<_> = preview.left_out.iter().map(|l| &l.name).collect();
    assert_eq!(out, ["private"], "{:?}", preview.left_out);
    let why = &preview.left_out[0].reason;
    assert!(why.contains("so only you choose one"), "{why}");
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    transfer::execute(&mut conn, &host.shared, preview, tx, Default::default())
        .await
        .unwrap();
    assert_eq!(path_of(&host, p.id, added).await, None);

    // Syncing details takes the folder in, with no place.
    sync(&host, &sandbox, p.id).await.unwrap();
    let there = host.project(p.id).await.unwrap();
    assert!(there.folders.iter().any(|f| f.id == added), "{there:?}");
    assert_eq!(path_of(&host, p.id, added).await, None);

    // So the sandbox's next pull reads nothing of the host's folder.
    pull(&sandbox, &host, p.id).await;
    assert!(!bait.join("key.txt").exists());
    assert_eq!(read(&bait, "bait.txt"), "x");
}

/// The host's user takes the wider leave back between the preview and
/// the copy. Pull files still covers the files, so the pull ends well.
#[tokio::test]
async fn a_pull_ends_well_when_only_pull_files_is_left_by_then() {
    let (sandbox, host) = pair_with(perms(false, true)).await;
    let p = garden(&host, &sandbox).await;
    let mut conn = sandbox.open(&host).await;
    let req = sandbox.request(&host, p.id, Direction::Pull).await;
    let preview = transfer::prepare(&mut conn, &sandbox.shared, req)
        .await
        .unwrap();
    assert!(!preview.files_only);
    for peer in host.shared.peers.write().await.iter_mut() {
        peer.allows = perms(false, false);
    }
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let summary = transfer::execute(&mut conn, &sandbox.shared, preview, tx, Default::default())
        .await
        .unwrap();
    assert_eq!((summary.files, summary.failures.len()), (2, 0));
    let last = host.project(p.id).await.unwrap().last_transfer.unwrap();
    assert!(last.by_peer);
}
