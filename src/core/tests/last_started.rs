//! The transfer the Dock menu offers, and the project's place in the
//! list, stay on its project when a match with another computer's project
//! gives the project that computer's id.

use super::paired::*;
use super::*;
use crate::model::{Direction, LastStarted, TransferKind};
use crate::transfer::TransferRequest;

#[test]
fn syncing_details_that_match_a_project_keeps_its_dock_items_and_place() {
    let (a, b, c) = (Fixture::new(), Fixture::new(), Fixture::new());
    for f in [&a, &b, &c] {
        f.act(Action::SetProjectsFolder(f.dir.path().join("Dev")));
    }
    for (x, y) in [(&a, &b), (&b, &a), (&a, &c), (&c, &a)] {
        pair(x, y, Some(at(y)), None);
    }
    let p = a.create("garden-planner", "app");
    let root = p.folders[0].local_path.clone().unwrap();
    std::fs::write(root.join("main.rs"), "fn main() {}").unwrap();
    a.act(Action::Prepare(TransferRequest {
        peer: id(&b),
        project: p.id,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait_until(&a.core, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    a.act(Action::Execute);
    wait_until(&a.core, "the push", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    // Dragged here before the match; the other id is one removed since.
    let removed = uuid::Uuid::from_u128(7);
    a.act(Action::SetProjectOrder(vec![removed, p.id]));
    // C made its own garden-planner; syncing details with it matches them.
    let theirs = c.create("garden-planner", "app").id;
    a.act(Action::SelectPeer(id(&c)));
    a.act(Action::SyncDetails(p.id));
    let want = Some(LastStarted {
        kind: TransferKind::Push,
        project: theirs,
        peer: id(&b),
    });
    wait_until(&a.core, "the Dock menu to follow", |s| {
        s.me.last_started == want
    });
    assert_eq!(a.project().id, theirs);
    let saved = a.store().load_or_create_instance().unwrap();
    assert_eq!(saved.last_started, want);
    assert_eq!(saved.project_order, [removed, theirs]);
}
