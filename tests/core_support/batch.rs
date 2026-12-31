//! Batches between the two cores: pairing, projects with files, and
//! waiting for a batch's steps.

use super::{ALL, pairing_between, start, wait};
use project_transfer::core::{Action, AppCore, Batch, BatchStep, TransferState};
use project_transfer::model::{ProjectId, TransferKind};
use project_transfer::transfer::BatchRequest;
use std::path::Path;

/// A and B paired, each allowing the other everything, with B selected
/// on A.
pub fn paired(da: &Path, db: &Path) -> (AppCore, AppCore) {
    pair(start(da), start(db))
}

/// The same for two that have started already.
pub fn pair(a: AppCore, b: AppCore) -> (AppCore, AppCore) {
    let (a, b) = pairing_between(a, b, ALL);
    b.act(Action::AnswerPair(Some(ALL)));
    a.act(Action::ConfirmPairCode(true));
    let (a_id, b_id) = (a.state().me.id, b.state().me.id);
    // Only the selected one is asked how it is.
    wait(&a, "A to list B", |s| s.peer(b_id).is_some());
    a.act(Action::SelectPeer(b_id));
    wait(&a, "B to be online with its grants", |s| {
        s.peer(b_id)
            .is_some_and(|v| v.online && v.peer.granted == ALL)
    });
    wait(&b, "B to list A", |s| s.peer(a_id).is_some());
    (a, b)
}

/// A project on `core` with one folder `src/<name>` holding `files`.
pub fn project(core: &AppCore, dir: &Path, name: &str, files: &[(&str, &str)]) -> ProjectId {
    let folder = dir.join("src").join(name);
    for (rel, body) in files {
        let path = folder.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    core.act(Action::CreateProject {
        name: name.into(),
        folder,
    });
    core.settle();
    let s = core.state();
    s.projects.iter().rev().find(|p| p.name == name).unwrap().id
}

pub fn ask(a: &AppCore, b: &AppCore, kind: TransferKind, projects: Vec<ProjectId>) {
    a.act(Action::PrepareBatch(BatchRequest {
        peer: b.state().me.id,
        kind,
        projects,
        send_everything: false,
    }));
}

pub fn batch(core: &AppCore) -> Batch {
    match core.state().transfer.clone() {
        TransferState::Batch(b) => b,
        other => panic!("no batch open: {other:?}"),
    }
}

pub fn wait_for(core: &AppCore, what: &str, step: fn(&BatchStep) -> bool) -> Batch {
    wait(
        core,
        what,
        |s| matches!(&s.transfer, TransferState::Batch(b) if step(&b.step)),
    );
    batch(core)
}

pub fn compared(core: &AppCore) -> Batch {
    wait_for(core, "the batch to be compared", |s| *s == BatchStep::Ready)
}

pub fn finished(core: &AppCore) -> Batch {
    wait_for(core, "the batch to finish", |s| {
        matches!(s, BatchStep::Finished { .. })
    })
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
