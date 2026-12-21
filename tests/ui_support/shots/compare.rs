//! Compare project among the built-in commands.
use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use std::path::Path;

pub fn all(dir: &Path) {
    shot(dir, "73-compare", FakeBackend::seeded(), |h| {
        for label in [
            "Add command",
            "Built-in commands",
            "Compare project",
            "Desktop Swift Heron",
        ] {
            h.get_by_label(label).click_accesskit();
            h.run_ok();
        }
    });
}
