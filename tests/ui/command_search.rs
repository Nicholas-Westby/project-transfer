//! The search above a list of commands, and folding all of its output: the
//! list comes back as it was, and nothing is run, stopped or saved.

use super::chains::{click, enter};
use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::RunStatus;
use project_transfer::model::groups::Row;

#[test]
fn search_finds_built_ins_and_restores_the_list_without_changing_it() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let push = project_transfer::remote_commands::push_files(&[DESKTOP], 0);
        s.projects[0].commands.push(push);
    });
    let mut h = ui_harness(fake.clone());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_ok();
    h.get_by_label("Search commands").type_text(" pUsH ");
    h.run_ok();
    h.get_by_label("Edit Push files");
    assert!(h.query_by_label("Run Install git hooks").is_none());
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Run Install git hooks");
    enter(&mut h, "Search commands", "unmatched");
    h.get_by_label_contains("No matching commands");
    click(&mut h, "Clear search commands");
    h.get_by_label("Run Install git hooks");
    h.get_by_label("Edit Push files");
    assert!(fake.actions().is_empty());
}

#[test]
fn collapse_all_takes_in_filtered_and_running_rows_and_holds_for_the_next_run() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token");
        remote::token_run(s, &["remote line"], RunStatus::Exited(Some(0)));
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("remote line");
    enter(&mut h, "Search commands", "staging TOKEN");
    click(&mut h, "Collapse all command output");
    click(&mut h, "Clear search commands");
    h.get_by_label("Stop Install git hooks");
    let hide = "Hide output of Install git hooks";
    assert!(h.query_by_label(hide).is_none());
    assert!(h.query_by_label("remote line").is_none());
    click(&mut h, "Expand all command output");
    h.get_by_label("remote line");
    h.get_by_label(hide);
    click(&mut h, "Collapse all command output");
    fake.update(|s| {
        remote::token_run(s, &["new output"], RunStatus::Exited(Some(0)));
    });
    h.run_ok();
    assert!(h.query_by_label("new output").is_none());
    click(&mut h, "Finished. Output of API token");
    h.get_by_label("new output");
    assert!(h.query_by_label(hide).is_none());
    assert!(fake.actions().is_empty());
}

#[test]
fn remote_search_includes_the_project_and_history_returns_to_the_filtered_list() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token");
        let row = Row::There(DESKTOP, TOKEN);
        s.history.start(project_transfer::core::PastRun::new(
            s.projects[0].id,
            row,
            "Control API".into(),
        ));
    });
    let mut h = ui_harness(fake);
    click(&mut h, "2 remote commands");
    enter(&mut h, "Search remote commands", "garden token");
    h.get_by_label("Showing 1 of 2 commands");
    click(
        &mut h,
        "History of API token in garden-planner on Desktop Swift Heron",
    );
    h.get_by_label_contains("Run history for API token");
    click(&mut h, "Close");
    h.get_by_label("Showing 1 of 2 commands");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_ok();
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Commands on Desktop Swift Heron");
    assert!(h.query_by_label("Showing 1 of 2 commands").is_none());
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(
        h.query_by_label("Commands on Desktop Swift Heron")
            .is_none()
    );
}
