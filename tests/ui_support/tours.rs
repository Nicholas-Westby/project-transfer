//! The tours and what each is of, for the tests and the pictures.

use super::{FakeBackend, open_computers, remote, sample_preview};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::ui::App;
use std::sync::Arc;

/// Every tour by its name, with how many steps it has in the usual window
/// over the seeded state.
pub const ALL: [(&str, usize); 9] = [
    ("Projects", 5),
    ("Computers", 3),
    ("Folders", 4),
    ("Transfers", 5),
    ("Preview", 4),
    ("Commands", 6),
    ("Writing a command", 5),
    ("Scratchpad", 3),
    ("Settings", 5),
];

/// The state the tour called `name` starts from.
pub fn backend(name: &str) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| match name {
        "Preview" => s.transfer = TransferState::Ready(sample_preview(s)),
        // Only a command that has run has a history.
        "Commands" => remote::history(s),
        // Choose folder goes under a path this long in a narrow window.
        "Settings" => s.me.projects_folder = "/Users/jdoe/Documents/Work/Shared projects".into(),
        _ => {}
    });
    f
}

/// Opens the sheet the tour called `name` is of, where it is of one.
pub fn host(h: &mut Harness<'static, App>, name: &str) {
    match name {
        "Computers" => open_computers(h),
        "Writing a command" => h.get_by_label("Add command").click_accesskit(),
        "Scratchpad" | "Settings" => h.get_by_label(name).click_accesskit(),
        _ => {}
    }
    h.run_steps(5);
}

/// Asks for the tour, and starts it.
pub fn start(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_label(&format!("Tour · {name}")).click_accesskit();
    h.run_steps(4);
    h.get_by_label("Start tour").click_accesskit();
    h.run_steps(4);
}
