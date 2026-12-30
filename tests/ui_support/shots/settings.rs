//! Settings: its first tab, the ignore list, and what its search finds.

use super::{FakeBackend, fixed_address, shot, shot_at};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;
use std::path::Path;

/// Settings with `query` in its search.
fn searched(h: &mut Harness<'static, App>, query: &str) {
    h.get_by_label("Settings").click_accesskit();
    fixed_address(h);
    h.run_ok();
    h.get_by_label("Search settings").focus();
    h.get_by_label("Search settings").type_text(query);
}

pub fn all(dir: &Path) {
    shot(dir, "13-settings", FakeBackend::seeded(), |h| {
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        fixed_address(h);
    });
    shot(dir, "13m-settings-backup", FakeBackend::seeded(), |h| {
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        fixed_address(h);
        h.run_ok();
        h.get_by_label("Copy terminal command").scroll_to_me();
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.me.extra_ignores = vec!["*.log".into(), "app/exports/".into()]);
    shot(dir, "13b-settings-patterns", f, |h| {
        h.get_by_label("Settings").click_accesskit();
        fixed_address(h);
        h.get_by_label("Ignore list").click_accesskit();
        h.run_ok();
        h.get_by_label("Add to always include").scroll_to_me();
    });
    for (id, query) in [
        ("13c-settings-search", "voice"),
        ("13d-settings-search-parts", "size"),
        ("13e-settings-search-ignores", "exclude"),
        ("13j-settings-search-nothing", "printer"),
    ] {
        shot(dir, id, FakeBackend::seeded(), |h| searched(h, query));
    }
    let size = [450.0, 300.0];
    let id = "13k-settings-search-450x300";
    shot_at(dir, id, FakeBackend::seeded(), size, |h| {
        searched(h, "voice");
    });
}
