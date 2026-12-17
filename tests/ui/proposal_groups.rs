use super::proposals::{settle, with};
use crate::ui_support::{proposals, ui_harness};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::proposals::Decision;
use project_transfer::ui::Backend;

#[test]
fn group_edits_show_the_source_and_destination_and_accept_the_layout_reviewed() {
    let fake = with(proposals::groups);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    h.get_by_label("Command groups for garden-planner");
    h.get_by_label_contains("Create group “Release tools”");
    h.get_by_label_contains(
        "Move “Deploy preview” from “Ungrouped” to “Release tools” at position 1",
    );
    h.get_by_label("Accept").click_accesskit();
    h.run_steps(2);
    let s = fake.snapshot();
    let hash = project_transfer::proposals::groups::review(&s.proposals[0], 0, &s.projects, &s.me)
        .unwrap()
        .hash;
    assert!(fake.actions().iter().any(
        |a| matches!(a,Action::Proposal(d) if d.items == [(0,Decision::Accept{shown:hash.clone()})])
    ));
}

#[test]
fn a_group_that_needs_a_new_command_can_be_accepted_together_with_it() {
    let fake = with(proposals::with_groups);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    h.get_by_label_contains("Move “Package” from “Ungrouped”");
    assert!(
        h.get_by_label("Accept Command groups for garden-planner")
            .accesskit_node()
            .is_disabled()
    );
    h.get_by_label("Accept all").click_accesskit();
    h.run_ok();
    let [Action::Proposal(d)] = &fake.actions()[..] else {
        panic!("{:?}", fake.actions())
    };
    assert_eq!(d.items.len(), 2);
    assert!(
        d.items
            .iter()
            .all(|(_, decision)| matches!(decision, Decision::Accept{shown} if !shown.is_empty()))
    );
}

/// The layout is this computer's user's to change while a proposal waits.
#[test]
fn edits_that_no_longer_fit_still_show_with_why_they_cannot_be_accepted() {
    let fake = with(proposals::groups_made_since);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    h.get_by_label_contains("Create group “Release tools”");
    h.get_by_label_contains("Move “Deploy preview” to “Release tools” at position 1");
    // Nothing the proposing program would be told to do instead.
    h.get_by_label_contains("The groups on this computer changed since this was proposed");
    assert!(h.get_by_label("Accept").accesskit_node().is_disabled());
}
