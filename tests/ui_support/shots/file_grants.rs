//! A proposed Push files, revised to need approval for each transfer.
use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use std::path::Path;

pub fn all(dir: &Path) {
    let f = FakeBackend::seeded();
    f.update(|s| {
        crate::ui_support::proposals::new_one(s);
        s.proposals[0].items[0].what = project_transfer::proposals::What::PushFiles;
    });
    shot(dir, "72-gated-proposal", f, |h| {
        h.get_by_label("Revise for Push files for garden-planner")
            .click_accesskit();
        h.run_ok();
        h.get_by_label("Require approval for every remote run")
            .click_accesskit();
    });
}
