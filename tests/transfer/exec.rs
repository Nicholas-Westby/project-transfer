//! The executable bit next to Windows, which keeps none, so every file it
//! sends says it doesn't run: the copy here keeps the bit it has, and a file
//! new here gets none. So it is with a disk that keeps none, on any system.
//! Between two Macs the bit travels as it is, unless the user of the one that
//! gets the file changed it there.
#![cfg(unix)]

use crate::support::*;
use project_transfer::ignore_rules::IgnoreSpec;
use project_transfer::manifest::{Change, Kind};
use project_transfer::model::{Direction, Os};
use project_transfer::protocol::{Request, Response};
use project_transfer::transfer;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn runs(p: &Path) -> bool {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o111 != 0
}

fn make_runnable(p: &Path) {
    give(p, true);
}

fn give(p: &Path, runs: bool) {
    let mode = if runs { 0o755 } else { 0o644 };
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Plays the pushing computer by hand, which says what it runs when it asks
/// for the folder scan.
#[tokio::test]
async fn a_push_from_windows_keeps_the_bit_here() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "install", "old");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    let dest = b.dev().join("app");
    for (from_os, kept) in [(Os::Windows, true), (Os::MacOs, false)] {
        make_runnable(&dest.join("install"));
        let new = format!("new from {from_os:?}");
        let mut conn = a.open(&b).await;
        let scan = Request::Manifest {
            project: p.id,
            folder: p.primary,
            ignore: IgnoreSpec::default(),
            folder_name: "app".into(),
            project_name: "Garden".into(),
            multi_folder: false,
            from_os: Some(from_os),
            home_hint: None,
            name_ignored_dirs: true,
            want_baseline: false,
            check: false,
            pass: None,
            quick: false,
            bound: false,
        };
        let answer = conn.request(&scan).await.unwrap();
        assert!(matches!(answer, Response::Manifest(_)), "{answer:?}");
        let begin = Request::BeginPush {
            project: a.project(p.id).await.unwrap(),
            folder: p.primary,
            expected_path: dest.display().to_string(),
            home_hints: Default::default(),
            only: false,
            pass: None,
            bound: false,
            own_times: false,
        };
        assert_eq!(conn.request(&begin).await.unwrap(), Response::Ok);
        for rel in ["install", new.as_str()] {
            let put = Request::PutFile {
                rel: rel.into(),
                size: 3,
                mtime_ms: 5,
                exec: false,
            };
            conn.send(&put).await.unwrap();
            conn.send_raw(b"new").await.unwrap();
            assert_eq!(conn.recv().await.unwrap(), Response::Ok);
        }
        assert_eq!(read(&dest, "install"), "new");
        assert_eq!(runs(&dest.join("install")), kept, "pushed from {from_os:?}");
        assert!(!runs(&dest.join(&new)), "a file new here gets no bit");
    }
}

/// The other computer here is a Mac, so the connection is told what it runs
/// after the preview, as a Windows folder scan would have said.
#[tokio::test]
async fn a_pull_from_windows_keeps_the_bit_here() {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("app");
    write(&theirs, "install", "old");
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    pull(&a, &b, p.id).await;
    let mine = a.dev().join("app");
    for (os, kept) in [(Os::Windows, true), (Os::MacOs, false)] {
        make_runnable(&mine.join("install"));
        write(&theirs, "install", &format!("from {os:?}"));
        let mut conn = a.open(&b).await;
        let req = a.request(&b, p.id, Direction::Pull).await;
        let mut preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
        // Next to Windows no scan says of any file that it runs.
        preview.folders[0].own_bit = Default::default();
        // The folder scan told the connection what the other computer runs.
        assert_eq!(conn.peer_os(), Some(Os::current()));
        conn.set_peer_os(os);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let cancel = Default::default();
        let summary = transfer::execute(&mut conn, &a.shared, preview, tx, cancel)
            .await
            .unwrap();
        assert!(summary.failures.is_empty(), "{:?}", summary.failures);
        assert_eq!(read(&mine, "install"), format!("from {os:?}"));
        assert_eq!(runs(&mine.join("install")), kept, "pulled from {os:?}");
    }
}

/// A script that someone let run on a server stays so there, however often
/// its text is pushed to it, and what the pushing computer changes of that
/// goes.
#[tokio::test]
async fn a_bit_that_was_changed_there_stays() {
    let (a, b) = pair_full().await;
    let mine = a.project_dir("app");
    write(&mine, "run.sh", "one");
    let p = a.add_project("Garden", &[("app", &mine)]).await;
    push(&a, &b, p.id, false).await;
    let theirs = b.dev().join("app");
    for direction in [Direction::Push, Direction::Pull] {
        let (from, to) = match direction {
            Direction::Push => (&mine, &theirs),
            Direction::Pull => (&theirs, &mine),
        };
        let go = async || {
            let mut conn = a.open(&b).await;
            let req = a.request(&b, p.id, direction).await;
            let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
            let newer: Vec<_> = preview.folders[0].newer.iter().cloned().collect();
            let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
            let went = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default());
            assert!(went.await.unwrap().failures.is_empty());
            (newer, read(to, "run.sh"), runs(&to.join("run.sh")))
        };
        let is = |newer: &[&str], text: &str, bit| {
            let newer: Vec<String> = newer.iter().map(|n| n.to_string()).collect();
            (newer, text.to_owned(), bit)
        };
        for bit in [true, false] {
            for copy in [from, to] {
                give(&copy.join("run.sh"), !bit);
            }
            let text = format!("{direction:?} {bit}");
            write(from, "run.sh", &text);
            assert_eq!(go().await, is(&[], &text, !bit), "its text alone");
            give(&to.join("run.sh"), bit);
            assert_eq!(go().await, is(&["run.sh"], &text, bit));
            write(from, "run.sh", &format!("{text} again"));
            assert_eq!(go().await, is(&[], &format!("{text} again"), bit));
            // Both are alike once the other one is changed too, and what
            // that one does from there on goes.
            give(&from.join("run.sh"), bit);
            assert_eq!(go().await.2, bit);
            give(&from.join("run.sh"), !bit);
            assert_eq!(go().await, is(&[], &format!("{text} again"), !bit));
        }
    }
}

/// Such a disk shows every file with the same bit. The one under these tests
/// keeps it, so the preview is told as a scan would have.
#[tokio::test]
async fn what_comes_from_a_disk_without_the_bit_keeps_the_one_it_replaces() {
    let (a, b) = pair_full().await;
    let mine = a.project_dir("app");
    write(&mine, "install", "old");
    let p = a.add_project("Garden", &[("app", &mine)]).await;
    push(&a, &b, p.id, false).await;
    let theirs = b.dev().join("app");
    let ways = [Direction::Push, Direction::Pull];
    for (direction, kept) in ways.into_iter().flat_map(|d| [(d, true), (d, false)]) {
        let (from, to) = match direction {
            Direction::Push => (&mine, &theirs),
            Direction::Pull => (&theirs, &mine),
        };
        let text = format!("{direction:?} {kept}");
        write(from, "install", &text);
        give(&from.join("install"), !kept);
        give(&to.join("install"), kept);
        let mut conn = a.open(&b).await;
        let req = a.request(&b, p.id, direction).await;
        let mut preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
        let f = &mut preview.folders[0];
        f.no_exec = true;
        let Change::Update { entry, .. } = &mut f.plan.changes[0] else {
            panic!("{:?}", f.plan);
        };
        let Kind::File { exec, .. } = &mut entry.kind else {
            panic!("{entry:?}");
        };
        *exec = kept;
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let went = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default());
        assert!(went.await.unwrap().failures.is_empty());
        assert_eq!(read(to, "install"), text);
        assert_eq!(runs(&to.join("install")), kept, "{text}");
    }
}
