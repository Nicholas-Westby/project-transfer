use super::chains::click;
use super::proposals::{settle, with};
use crate::ui_support::{FakeBackend, proposals, ui_harness};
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
    click(&mut h, "2. Command groups for garden-planner, Unreviewed");
    settle(&mut h);
    h.get_by_label_contains("Move “Package” from “Ungrouped”");
    // By name: only the edits above are numbered.
    h.get_by_label("This moves Package. Accept that one first, or accept all together.");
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
    // Which speaks for itself: there is no list to open it in.
    assert!(h.query_by_label_contains("Item 1").is_none());
}

/// The edits can move a command that computer may not run, and a reader
/// may take the move for leave to run it.
#[test]
fn the_sheet_says_that_a_move_lets_nobody_run_the_command() {
    let mut h = ui_harness(with(proposals::groups));
    settle(&mut h);
    h.get_by_label_contains("Moving a command doesn't let Desktop Swift Heron run it");
}

/// It tells a paired computer the names of commands it may not run.
#[test]
fn the_setting_says_what_a_paired_computer_can_list_while_it_is_on() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.run_ok();
    click(&mut h, "Settings");
    let on = "it can list the ignore rules and the names and groups of all commands in projects \
              that both computers have or that it may push or pull, including commands it can't \
              run";
    h.get_by_label_contains(on);
    click(&mut h, "Let paired computers propose commands");
    assert!(h.query_by_label_contains(on).is_none());
    h.get_by_label_contains(
        "Paired computers can't list your command groups or ignore rules either.",
    );
}

/// A changed command behind a folded heading may no longer be accepted
/// as part of a batch that was ready a moment ago.
#[test]
fn accept_all_waits_for_a_folded_item_to_be_reviewed_again_after_it_changed() {
    let fake = with(proposals::with_groups);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    click(&mut h, "2. Command groups for garden-planner, Unreviewed");
    settle(&mut h);
    assert!(!h.get_by_label("Accept all").accesskit_node().is_disabled());
    h.get_by_label("1. New command: Package in garden-planner, Viewed");
    fake.update(|s| {
        let project = s.proposals[0].items[0].project;
        let p = s.projects.iter_mut().find(|p| p.id == project).unwrap();
        p.folders[0].local_path = Some("/new/place".into());
    });
    settle(&mut h);
    h.get_by_label("Review item 1 before accepting all.");
    assert!(h.get_by_label("Accept all").accesskit_node().is_disabled());
    click(&mut h, "Accept all");
    assert!(fake.actions().is_empty());
    click(
        &mut h,
        "1. New command: Package in garden-planner, Unreviewed",
    );
    settle(&mut h);
    assert!(!h.get_by_label("Accept all").accesskit_node().is_disabled());
}
