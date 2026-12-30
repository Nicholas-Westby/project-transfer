use super::chains::{click, enter};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::backup::Operation::{Backup, Restore};
use project_transfer::core::Action;
use project_transfer::ui::Backend;
use std::path::PathBuf;

#[test]
fn settings_asks_for_the_path_and_explicit_restore_confirmation() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let file = r"C:\Users\Tester\My backup.json";
    click(&mut h, "Settings");
    click(&mut h, "Back up configuration");
    enter(&mut h, "Backup file", file);
    click(&mut h, "Include global settings");
    click(&mut h, "Save backup");
    assert_eq!(
        fake.actions(),
        vec![Action::Backup(PathBuf::from(file), false)]
    );

    click(&mut h, "Settings");
    click(&mut h, "Restore configuration");
    enter(&mut h, "Backup file", file);
    let disabled = |h: &egui_kittest::Harness<'static, project_transfer::ui::App>| {
        h.get_by_role_and_label(Role::Button, "Close and restore")
            .accesskit_node()
            .is_disabled()
    };
    assert!(disabled(&h));
    click(&mut h, "Replace all current projects and commands");
    assert!(!disabled(&h));
    enter(&mut h, "Backup file", "different.json");
    assert!(disabled(&h));
    click(&mut h, "Replace all current projects and commands");
    click(&mut h, "Close and restore");
    assert_eq!(
        fake.actions().last(),
        Some(&Action::Restore("different.json".into(), true))
    );
}

#[test]
fn either_command_can_be_added_described_and_run_without_a_script() {
    for op in [Backup, Restore] {
        let fake = FakeBackend::seeded();
        let p = fake.snapshot().projects[0].id;
        let mut h = ui_harness(fake.clone());
        click(&mut h, "Add command");
        click(&mut h, "Built-in commands");
        click(&mut h, op.label());
        enter(&mut h, "Description (optional)", "Saved locally");
        click(&mut h, &format!("Add {}", op.label()));
        assert_eq!(
            fake.actions(),
            vec![Action::ConfigurationCommand(
                p,
                None,
                op,
                "Saved locally".into()
            )]
        );
        let c = project_transfer::remote_commands::configuration(op, 0);
        let id = c.id;
        fake.update(|s| s.projects[0].commands.insert(0, c));
        h.run_ok();
        click(&mut h, &format!("Edit {}", op.label()));
        enter(&mut h, "Description (optional)", "Custom description");
        click(&mut h, "Save description");
        assert_eq!(
            fake.actions().last(),
            Some(&Action::ConfigurationCommand(
                p,
                Some(id),
                op,
                "Custom description".into()
            ))
        );
        click(&mut h, &format!("Run {}", op.label()));
        h.get_by_role_and_label(Role::TextInput, "Backup file");
    }
}

/// What Settings says about backups while it has changes.
const UNSAVED: &str = "Save or cancel your changes to Settings before backing up or restoring.";

#[test]
fn the_note_about_unsaved_settings_takes_the_keyboard_from_nothing_under_it() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Settings");
    click(&mut h, "Advanced");
    let field = "Timeout in minutes";
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_ok();
    // A key a frame, as a person types: the first one brings the note, and
    // the second one must still find the field.
    for key in ["2", "5"] {
        h.input_mut().events.push(egui::Event::Text(key.into()));
        h.run_ok();
        assert_eq!(focused_name(&h), field, "after {key}");
    }
    click(&mut h, "General");
    h.get_by_label(UNSAVED);
    click(&mut h, "Advanced");
    h.get_by_label(field).focus();
    h.run_ok();
    let typed = h.get_by_role_and_label(Role::TextInput, field);
    assert_eq!(typed.accesskit_node().value().as_deref(), Some("25"));
    // Back to what is saved, the note goes, and the field stays as well.
    h.key_press(egui::Key::Backspace);
    h.run_ok();
    h.key_press(egui::Key::Backspace);
    h.run_ok();
    for key in ["1", "0"] {
        h.input_mut().events.push(egui::Event::Text(key.into()));
        h.run_ok();
    }
    assert_eq!(focused_name(&h), field);
    click(&mut h, "General");
    assert!(h.query_by_label(UNSAVED).is_none());

    let take = "Let paired computers propose commands";
    let ticked = |h: &egui_kittest::Harness<'static, project_transfer::ui::App>| {
        let node = h.get_by_role_and_label(Role::CheckBox, take);
        node.accesskit_node().toggled()
    };
    let was = ticked(&h);
    h.get_by_role_and_label(Role::CheckBox, take).focus();
    h.run_ok();
    h.key_press(egui::Key::Space);
    h.run_ok();
    assert_ne!(ticked(&h), was);
    assert!(matches!(was, Some(Toggled::True | Toggled::False)));
    h.get_by_label(UNSAVED);
    assert_eq!(focused_name(&h), take);
    h.key_press(egui::Key::Space);
    h.run_ok();
    assert_eq!(ticked(&h), was);
    assert_eq!(focused_name(&h), take);
    assert!(fake.actions().is_empty());
}

#[test]
fn settings_gives_the_command_that_backs_up_from_a_terminal() {
    let mut h = ui_harness(FakeBackend::seeded());
    click(&mut h, "Settings");
    let copy = "Copy terminal command";
    assert!(h.query_by_label(copy).is_none(), "it knows no program");
    let program = PathBuf::from("/opt/Project Transfer");
    h.state_mut().view.program = Some(program.clone());
    h.run_ok();
    let typed = project_transfer::cli::typed_backup(&program);
    assert!(typed.contains("/opt/Project Transfer' backup"), "{typed}");
    h.get_by_label(&format!(
        "From a terminal, also while the app is open: {typed}"
    ));
    h.get_by_label(copy).click_accesskit();
    h.step();
    let copied = h.output().platform_output.commands.iter().any(|c| match c {
        egui::OutputCommand::CopyText(text) => *text == typed,
        _ => false,
    });
    assert!(copied);
    h.run_ok();
    h.get_by_label("Copied.");
}
