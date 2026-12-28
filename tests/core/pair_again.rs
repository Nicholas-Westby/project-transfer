//! A project shared with a computer whose pairing a version of the app from
//! before protocol 6 made.

use crate::core_support::*;
use project_transfer::core::{Action, AppCore, TransferState};
use project_transfer::model::{Direction, InstanceId, ProjectId};
use project_transfer::transfer::{Preview, TransferRequest};
use std::path::Path;

/// Pairs the two, whatever they were before.
fn pair(a: AppCore, b: AppCore) -> (AppCore, AppCore) {
    let (a_id, b_id) = (a.state().me.id, b.state().me.id);
    let (a, b) = pairing_between(a, b, ALL);
    b.act(Action::AnswerPair(Some(ALL)));
    a.act(Action::ConfirmPairCode(true));
    a.act(Action::SelectPeer(b_id));
    wait(&a, "B to be online", |s| {
        s.peer(b_id).is_some_and(|v| v.online)
    });
    wait(&b, "B to list A", |s| s.peer(a_id).is_some());
    (a, b)
}

/// What a push of `project` to `peer` would do, then does it.
fn push(a: &AppCore, peer: InstanceId, project: ProjectId) -> Preview {
    a.act(Action::Prepare(TransferRequest {
        peer,
        project,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait(a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    let TransferState::Ready(preview) = a.state().transfer.clone() else {
        unreachable!()
    };
    a.act(Action::Execute);
    wait(a, "the push to finish", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    a.act(Action::DismissTransfer);
    a.settle();
    preview
}

fn files_in(dir: &Path) -> Vec<String> {
    let names = std::fs::read_dir(dir).unwrap();
    let mut names: Vec<_> = names
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn it_goes_on_as_it_was_once_paired_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = pair(start(da.path()), start(db.path()));
    let (a_id, b_id) = (a.state().me.id, b.state().me.id);
    let src = da.path().join("src/app");
    std::fs::create_dir_all(&src).unwrap();
    for name in ["beds.txt", "seeds.txt"] {
        std::fs::write(src.join(name), name).unwrap();
    }
    a.act(Action::CreateProject {
        name: "Garden".into(),
        folder: src.clone(),
    });
    a.settle();
    let project = a.state().projects[0].id;
    assert_eq!(push(&a, b_id, project).counts().added, 2);
    wait(&b, "B to record the push", |s| {
        s.project(project)
            .is_some_and(|p| p.last_transfer.is_some())
    });
    let dest = db.path().join("Dev/app");
    assert_eq!(files_in(&dest), ["beds.txt", "seeds.txt"]);
    drop((a, b));
    for dir in [da.path(), db.path()] {
        left_by_an_older_version(dir);
    }
    // Meanwhile one file goes and another comes on A.
    std::fs::remove_file(src.join("seeds.txt")).unwrap();
    std::fs::write(src.join("water.txt"), "water.txt").unwrap();

    let (a, b) = (start(da.path()), start(db.path()));
    let before = a.state().projects[0].last_transfer.clone().unwrap();
    assert_eq!(before.peer, b_id);
    // Nothing goes to it, and the reason is this one.
    a.act(Action::Prepare(TransferRequest {
        peer: b_id,
        project,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait(&a, "the push to be refused", |s| {
        matches!(s.transfer, TransferState::Failed(_))
    });
    let refused = format!("{:?}", a.state().transfer);
    assert!(refused.contains("has to be paired again"), "{refused}");
    a.act(Action::DismissTransfer);
    a.settle();

    let (a, b) = pair(a, b);
    assert_eq!(a.state().peers.len(), 1);
    assert_eq!(a.state().peer(b_id).unwrap().peer.allows, ALL);
    let preview = push(&a, b_id, project);
    let counts = preview.counts();
    assert_eq!((counts.added, counts.removed_files), (1, 1), "{counts:?}");
    // The record of the first push is still there: without it, nothing
    // would show that A ever had the file it has removed on B.
    assert!(preview.folders[0].unproven.is_empty(), "{preview:?}");
    assert_eq!(files_in(&dest), ["beds.txt", "water.txt"]);
    let on_b = b.state().project(project).unwrap().clone();
    assert_eq!(on_b.last_transfer.unwrap().peer, a_id);
}
