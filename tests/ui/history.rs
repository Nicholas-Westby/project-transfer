//! A command's runs of this session: what was supplied stays out of sight
//! until asked for, and clearing them asks first.

use super::chains::click;
use crate::ui_support::remote::{self, HOOKS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::groups::Row;
use project_transfer::ui::Backend;

#[test]
fn local_history_hides_inputs_and_requires_confirmation_to_clear_just_one_row() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h.get_by_label("Run history for Install git hooks");
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("INPUT_VERSION = v2.3.1");
    h.get_by_label_contains("Hide inputs for run 2")
        .click_accesskit();
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.input_mut().focused = false;
    h.run_ok();
    h.input_mut().focused = true;
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    click(&mut h, "Clear history");
    assert!(fake.actions().is_empty());
    click(&mut h, "Clear these runs");
    let p = fake.snapshot().projects[0].id;
    assert_eq!(fake.actions(), [Action::ClearHistory(p, Row::Here(HOOKS))]);
}
