//! Windows UI Automation uses these two requests in place of a click.

use crate::ui_support::{FakeBackend, ui_harness};
use egui::Event;
use egui::accesskit::{Action, ActionRequest, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

fn exercise(h: &mut Harness<'static, App>, role: Role, label: &str) {
    for open in [false, true, true, false, false] {
        let action = if open {
            Action::Expand
        } else {
            Action::Collapse
        };
        let (target_node, target_tree) = h
            .get_by_role_and_label(role, label)
            .accesskit_node()
            .locate();
        h.event(Event::AccessKitActionRequest(ActionRequest {
            target_node,
            target_tree,
            action,
            data: None,
        }));
        h.run_ok();
        let node = h.get_by_role_and_label(role, label);
        assert_eq!(
            node.accesskit_node().data().is_expanded(),
            Some(open),
            "{label} after {action:?}"
        );
        if role == Role::ComboBox {
            assert_eq!(h.query_by_role(Role::Menu).is_some(), open);
        }
        if label == "Primary" {
            assert_eq!(
                h.query_by_label("Commands run in the primary folder.")
                    .is_some(),
                open
            );
        }
        if label == "Activity" {
            assert_eq!(h.state().view.activity_open, open);
        }
    }
}

#[test]
fn expand_and_collapse_set_the_state_even_when_repeated() {
    let mut h = ui_harness(FakeBackend::seeded());
    exercise(
        &mut h,
        Role::ComboBox,
        "Desktop Swift Heron, choose a computer",
    );
    exercise(&mut h, Role::Button, "Activity");
    exercise(&mut h, Role::Button, "Primary");
    h.get_by_role_and_label(Role::Button, "Settings")
        .click_accesskit();
    h.run_ok();
    h.get_by_label("Advanced").click_accesskit();
    h.run_ok();
    exercise(&mut h, Role::DisclosureTriangle, "The app's own types");
    let fake = FakeBackend::seeded();
    fake.update(crate::ui_support::compact::compact);
    let mut h = ui_harness(fake.clone());
    exercise(&mut h, Role::Button, "Fetch dependencies");
    assert!(fake.actions().is_empty());
}
