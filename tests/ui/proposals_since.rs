//! What went on here since a proposal came: a name that a command here has
//! by now, a step whose command is gone, and the name an item was saved by.

use super::chains::click;
use crate::ui_support::elsewhere::{ANNOUNCE, FORMAT, TOOLS, proposed};
use crate::ui_support::proposals::new_one;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::proposals::Decision;
use project_transfer::ui::App;
use std::sync::Arc;

type Window = Harness<'static, App>;

fn with(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = ui_harness(fake.clone());
    settled(&mut h);
    (fake, h)
}

fn settled(h: &mut Window) {
    h.run_steps(5);
    h.run_ok();
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn off(h: &Window) -> bool {
    h.get_by_label("Accept").accesskit_node().is_disabled()
}

/// Told before anyone accepts it, with the way out.
#[test]
fn a_name_that_is_taken_by_now_is_said_and_another_one_accepted() {
    let (fake, mut h) = with(new_one);
    assert!(!off(&h));
    fake.update(|s| s.projects[0].commands[0].label = "Tag release".into());
    settled(&mut h);
    assert!(off(&h));
    assert!(shows(
        &h,
        "`garden-planner` has a command named `Tag release` now. Choose Revise to give this one \
         another name, or reject it."
    ));
    click(&mut h, "Revise for Tag release in garden-planner");
    assert!(off(&h) && shows(&h, "Give this one another name, or reject it."));
    let name = h.get_by_role_and_label(Role::TextInput, "Label");
    name.focus();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Label")
        .type_text(" again");
    settled(&mut h);
    assert!(!off(&h) && !shows(&h, "has a command named"));
    click(&mut h, "Accept");
    let actions = fake.actions();
    let Some(Action::Proposal(d)) = actions.last() else {
        panic!("{actions:?}")
    };
    let Decision::Revise(r) = &d.items[0].1 else {
        panic!("{:?}", d.items)
    };
    assert_eq!(r.text.label, "Tag release again");
}

/// It has no script to show, and no revision brings it back.
#[test]
fn a_step_whose_command_is_gone_is_told_by_its_name() {
    let (fake, mut h) = with(proposed);
    fake.update(|s| {
        let tools = s.projects.iter_mut().find(|p| p.id == TOOLS).unwrap();
        for c in tools.commands.iter_mut() {
            c.deleted |= c.id == FORMAT || c.id == ANNOUNCE;
        }
    });
    settled(&mut h);
    let chain = "2. New chain: Release in garden-planner, Needs attention";
    click(&mut h, chain);
    assert!(shows(&h, "Format (deleted) · shared-tools"));
    assert!(shows(
        &h,
        "is gone from the project shared-tools, so the chain can't be accepted."
    ));
    assert!(!shows(&h, "Revise for Release"));
}
