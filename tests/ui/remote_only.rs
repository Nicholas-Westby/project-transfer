//! A project only the other computer has: listed under it, and pulled
//! from there, or why it can't be.

use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::Direction;

#[test]
fn a_project_only_on_the_peer_is_listed_and_pulls() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Only on Desktop Swift Heron");
    h.get_by_label("seed-catalog");
    h.get_by_label("Pull seed-catalog").click();
    h.run();
    match &fake.actions()[..] {
        [Action::Prepare(req)] => {
            assert_eq!(req.direction, Direction::Pull);
            assert_eq!(req.project, uuid::Uuid::from_u128(12));
        }
        other => panic!("expected one Prepare, got {other:?}"),
    }
}

#[test]
fn after_cancelling_a_first_pull_its_project_patterns_can_still_be_removed() {
    let fake = FakeBackend::seeded();
    let id = uuid::Uuid::from_u128(12);
    fake.update(|s| {
        s.me.project_ignores
            .entry(id)
            .or_default()
            .patterns
            .push("exports/".into());
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Project ignores (1) for seed-catalog")
        .click();
    h.run();
    h.get_by_label("Remove exports/").click();
    h.run();
    h.get_by_label("Save ignores").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::SetProjectIgnores(id, Default::default())]
    );
}

#[test]
fn pulling_a_remote_only_project_says_why_it_cannot() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.peers[0].peer.granted.may_pull_from_me = false);
    let mut h = ui_harness(fake.clone());
    // Under the project's own Pull and Sync buttons, and in the list.
    let reasons = h.get_all_by_label_contains("doesn't allow pulls to this computer");
    assert_eq!(reasons.count(), 3);
    h.get_by_label("Pull seed-catalog").click();
    h.run();
    assert!(fake.actions().is_empty());
}
