//! What Settings says about ignore patterns, and how it checks them.

use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::ui::App;
use std::sync::Arc;

fn open_settings(fake: Arc<FakeBackend>) -> Harness<'static, App> {
    let mut h = ui_harness(fake);
    h.get_by_label("Settings").click();
    h.run();
    h.get_by_label("Ignore list").click();
    h.run();
    h
}

#[test]
fn settings_explain_where_paths_start() {
    let mut h = open_settings(FakeBackend::seeded());
    h.get_by_label("Pattern guide").click_accesskit();
    h.run();
    h.get_by_label_contains("Paths start inside each project folder");
    h.get_by_label("/src/tmp/");
    h.get_by_label_contains("ignore files straight from a transfer's preview");
    h.get_by_label_contains("even on Windows");
    h.get_by_label_contains("except inside a folder that is left out");
}

#[test]
fn a_bad_pattern_is_explained_before_it_is_added() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(fake.clone());
    let field = h.get_by_role_and_label(Role::TextInput, "New pattern");
    field.focus();
    field.type_text("{a,b");
    h.run();
    h.get_by_label_contains("This pattern can't be used: unclosed");
    h.get_by_label("Add pattern").click();
    h.run();
    h.get_by_label("Save settings").click();
    h.run();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn a_pattern_typed_and_entered_at_once_is_added() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(fake.clone());
    h.get_by_role_and_label(Role::TextInput, "New pattern")
        .focus();
    h.run();
    // Typing and Enter in one frame, as when pasting and pressing Enter at
    // once; the harness's own helpers give each event a frame of its own.
    let enter = |pressed| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    let typed = egui::Event::Text("*.tmp".into());
    h.input_mut()
        .events
        .extend([typed, enter(true), enter(false)]);
    h.step();
    h.run();
    // Added by that Enter, not only by the Save that follows.
    h.get_by_label("Remove *.tmp");
    h.get_by_label("Save settings").click();
    h.run();
    let want = vec!["*.log".to_string(), "*.tmp".to_string()];
    assert!(
        fake.actions()
            .iter()
            .any(|a| matches!(a, Action::SetIgnores { extra, .. } if *extra == want)),
        "{:?}",
        fake.actions()
    );
}

#[test]
fn a_pattern_starting_with_a_folder_name_can_be_fixed() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.extra_ignores = vec!["app/src/tmp/".into()]);
    let mut h = open_settings(fake.clone());
    h.get_by_label_contains("Starts with the folder name app");
    // Settings scrolls: bring the button into sight, as a person would.
    h.get_by_label("Change to /src/tmp/").scroll_to_me();
    h.run();
    h.get_by_label("Change to /src/tmp/").click();
    h.run();
    assert!(
        h.query_by_label_contains("Starts with the folder name")
            .is_none()
    );
    h.get_by_label("Save settings").click();
    h.run();
    let want = vec!["/src/tmp/".to_string()];
    assert!(
        fake.actions()
            .iter()
            .any(|a| matches!(a, Action::SetIgnores { extra, .. } if *extra == want)),
        "{:?}",
        fake.actions()
    );
}

#[test]
fn a_project_can_save_both_kinds_of_pattern_without_changing_settings() {
    use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Project ignores").click();
    h.run();
    assert!(
        h.query_by_label("Only alongside, file name pattern")
            .is_none()
    );
    h.get_by_label("New pattern").focus();
    h.get_by_label("New pattern").type_text("exports/");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.get_by_label("Remove exports/");
    h.get_by_label("New pattern").type_text("bin/");
    h.run();
    h.get_by_label("Add condition").click();
    h.run();
    h.get_by_label("Only alongside");
    h.get_by_label("Only alongside, file name pattern")
        .type_text("*.csproj");
    h.run();
    h.get_by_label("Save ignores").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::SetProjectIgnores(
            uuid::Uuid::from_u128(10),
            ProjectIgnores {
                patterns: vec!["exports/".into()],
                conditional: vec![Conditional::new("bin/", "*.csproj")],
            }
        )]
    );
}

#[test]
fn a_project_lists_the_rules_from_settings_as_settings_does() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Project ignores").click();
    h.run();
    h.get_by_label("Rules from Settings").click_accesskit();
    h.run();
    h.get_by_label_contains("__pycache__/");
    // The app's own temp files are always skipped: Settings has no rule
    // for them to find, so none is listed as coming from there.
    assert!(h.query_by_label_contains("pt-tmp").is_none());
}

#[test]
fn conditional_defaults_are_independent_of_the_ordinary_defaults() {
    use project_transfer::ignore_rules::Conditional;
    let fake = FakeBackend::seeded();
    let mut h = open_settings(fake.clone());
    h.get_by_label("bin/ alongside *.csproj").scroll_to_me();
    h.run();
    h.get_by_label("bin/ alongside *.csproj").click();
    h.run();
    h.get_by_label_contains("Untick bin/ above");
    h.get_by_label("bin/").scroll_to_me();
    h.run();
    h.get_by_label("bin/").click();
    h.run();
    assert!(h.query_by_label_contains("Untick bin/ above").is_none());
    h.get_by_label("Save settings").click();
    h.run();
    assert!(
        matches!(fake.actions().as_slice(), [Action::SetIgnores { conditional, removed_defaults, .. }]
        if conditional == &[Conditional::new("bin/", "*.csproj")] && removed_defaults.contains(&"bin/".into()))
    );
}

#[test]
fn preview_conditions_check_the_marker_and_use_the_scope_shown() {
    use project_transfer::core::TransferState;
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(crate::ui_support::sample_preview(s)));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Ignore files…").click();
    h.run();
    h.get_by_role_and_label(Role::TextInput, "Pattern")
        .type_text("*.map");
    h.run();
    h.get_by_label("Add condition").click();
    h.run();
    h.get_by_label("Only alongside, file name pattern")
        .type_text("/name");
    h.run();
    h.get_by_label_contains("without a folder path");
    h.get_by_label("Add to ignore list").click();
    h.run();
    assert!(fake.actions().is_empty());
    h.get_by_label("Remove condition").click();
    h.run();
    h.get_by_label("Add condition").click();
    h.run();
    h.get_by_label("Only alongside, file name pattern")
        .type_text("package.json");
    h.run();
    h.get_by_label_contains("scans both copies again");
    h.get_by_label("All projects").click();
    h.run();
    h.get_by_label("Add to ignore list").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::AddIgnore {
            project: None,
            pattern: "*.map".into(),
            alongside: Some("package.json".into())
        }]
    );
}
