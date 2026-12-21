//! Explain a path with the paths it suggests.
use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use std::path::Path;

pub fn all(dir: &Path) {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.transfer = TransferState::Ready(crate::ui_support::sample_preview(s));
    });
    shot(dir, "71-suggestions", f, |h| {
        h.get_by_label("Explain a path…").click_accesskit();
    });
}
