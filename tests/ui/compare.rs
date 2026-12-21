//! Compare project among the built-in commands.
use super::chains::click;
use crate::ui_support::{FakeBackend, ui_harness};
use project_transfer::core::Action;
use project_transfer::ui::Backend;

#[test]
fn compare_is_distinct_from_transfer_status_and_can_be_gated() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    for button in [
        "Add command",
        "Built-in commands",
        "Compare project",
        "Desktop Swift Heron",
        "Require approval for every remote run",
        "Add Compare project",
    ] {
        click(&mut h, button);
    }
    let [Action::ConfigureCompare(_, grant)] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert!(grant.gated);
    assert_eq!(grant.computers, vec![f.snapshot().peers[0].peer.id]);
}
