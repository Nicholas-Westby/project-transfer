//! What a tooltip says shows to the keyboard too (`tips::tip`): it reads
//! right for a mouse and for a key, and never tells a keyboard user only
//! to click.

mod ui_support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use ui_support::{FakeBackend, ui_harness};

/// With the keyboard on `control`, its tooltip says `says`, and nothing
/// says only to click.
fn tip_with_the_keyboard(control: &str, says: &str) {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_role_and_label(Role::Button, control).focus();
    h.run();
    h.get_by_label_contains(says);
    let only_click = |t: &str| t.contains("Click to");
    let found = h
        .query_all_by(|n| {
            n.label().is_some_and(|l| only_click(&l)) || n.value().is_some_and(|v| only_click(&v))
        })
        .count();
    assert_eq!(found, 0, "{control}: a tip says only to click");
}

#[test]
fn renaming_this_computer_reads_right_for_a_key() {
    tip_with_the_keyboard(
        "Studio Amber Otter, rename this computer",
        "Click or press Enter to rename this computer",
    );
}

#[test]
fn renaming_the_project_reads_right_for_a_key() {
    tip_with_the_keyboard(
        "garden-planner, rename project",
        "Click or press Enter to rename this project",
    );
}

#[test]
fn a_star_reads_right_for_a_key() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.watch.starred = vec![s.projects[0].id]);
    let mut h = ui_harness(fake);
    h.get_by_role_and_label(Role::Button, "Star").focus();
    h.run();
    h.get_by_label_contains("Click or press Enter to stop checking it.");
}
