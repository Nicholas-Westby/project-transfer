use super::chains::{click, enter};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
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
