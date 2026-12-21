//! A local folder's menu shows it in the file manager.
use super::chains::click;
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::Os;
use project_transfer::ui::Backend;

#[test]
fn reveal_targets_the_selected_local_folder() {
    let f = FakeBackend::seeded();
    let s = f.snapshot();
    let mut h = ui_harness(f.clone());
    let label = match Os::current() {
        Os::MacOs => "Reveal in Finder",
        Os::Windows => "Reveal in File Explorer",
        Os::Linux => "Open in file manager",
    };
    click(&mut h, "More for plant-data");
    click(&mut h, label);
    let p = &s.projects[0];
    assert_eq!(f.actions(), [Action::RevealFolder(p.id, p.folders[1].id)]);
    click(&mut h, "More for docs");
    assert!(h.query_by_label(label).is_none());
}
