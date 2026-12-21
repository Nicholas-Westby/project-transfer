//! Help as it answers a search.
use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use std::path::Path;

pub fn all(dir: &Path) {
    shot(dir, "70-help-search", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Search help").focus();
        h.get_by_label("Search help").type_text("rollback");
    });
    shot(dir, "70b-help-search-api", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Search help").focus();
        h.get_by_label("Search help").type_text("scratchpad notes");
    });
    // A heading brings its section, the examples in it whole.
    shot(dir, "70c-help-search-example", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_ok();
        h.get_by_label("Search help").focus();
        h.get_by_label("Search help").type_text("list the commands");
    });
}
