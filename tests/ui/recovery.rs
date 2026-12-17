use super::chains::{click, enter};
use crate::ui_support::{FakeBackend, recovery, ui_harness};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::recovery::Preferences;

#[test]
fn advanced_edits_the_budget_and_validates_it_before_saving() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Settings");
    assert!(h.query_by_label("Size limit in MB").is_none());
    click(&mut h, "Advanced");
    enter(&mut h, "Size limit in MB", "0");
    h.get_by_label("Enter a whole number of at least 1 MB.");
    assert!(
        h.get_by_label("Save settings")
            .accesskit_node()
            .is_disabled()
    );
    enter(&mut h, "Size limit in MB", "500");
    h.get_by_label_contains("smaller limit");
    click(&mut h, "Keep files that transfers replace or delete here");
    click(&mut h, "General");
    click(&mut h, "Save settings");
    assert_eq!(
        fake.actions(),
        vec![Action::SetRecovery(Preferences {
            enabled: false,
            limit_mb: 500
        })]
    );
}

#[test]
fn clearing_is_explicit_and_a_partial_search_can_restore_just_one_file() {
    let fake = recovery::seeded();
    let mut h = ui_harness(fake.clone());
    for b in ["Settings", "Advanced", "Recovery history…"] {
        click(&mut h, b);
    }
    enter(&mut h, "Search recovery history", "Calendar");
    assert!(h.query_by_label("README.md").is_none());
    h.get_by_label_contains("Restore src/Calendar.cs from")
        .click();
    h.run_ok();
    click(&mut h, "Clear recovery history…");
    h.get_by_label("Clear recovery history?");
    click(&mut h, "Cancel");
    assert_eq!(
        fake.actions(),
        vec![Action::ShowRecovery, Action::RecoverFile(1, None)]
    );
    click(&mut h, "Clear recovery history…");
    click(&mut h, "Clear history");
    assert!(fake.actions().contains(&Action::ClearRecovery));
}
