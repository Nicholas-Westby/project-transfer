//! Menus that open under a button, and the sheet one of them leads to.

use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use std::path::Path;

pub fn all(dir: &Path) {
    shot(dir, "19-peer-menu", FakeBackend::seeded(), |h| {
        h.get_by_label("Desktop Swift Heron, choose a computer")
            .click_accesskit();
    });
    // Clicked with the pointer, which then rests on Sort as it would.
    shot(dir, "19b-sort-menu", FakeBackend::seeded(), |h| {
        h.get_by_label("Sort").click();
    });
    shot(dir, "23-folder-menu", FakeBackend::seeded(), |h| {
        h.get_by_label("More for app").click_accesskit();
    });
    shot(
        dir,
        "23b-change-folder-on-peer",
        FakeBackend::seeded(),
        |h| {
            h.get_by_label("More for app").click_accesskit();
            h.run_ok();
            h.get_by_label("Change folder on Desktop Swift Heron…")
                .click_accesskit();
        },
    );
}
