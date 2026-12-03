//! Commands of several lines: typed into the command box, which says they
//! run as one script, and long ones leaving each sheet's buttons on the
//! window.

mod ui_support;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::ui::{App, Backend, Sheet, command_editor, run_sheet};
use ui_support::{FakeBackend, NoPicker, SMALLEST, build, ui_harness};

fn type_into(h: &mut Harness<'static, App>, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run();
}

/// The sheet's own button, drawn after the one that opened it.
fn click_last_button(h: &mut Harness<'static, App>, label: &str) {
    h.get_all_by_role_and_label(Role::Button, label)
        .last()
        .unwrap()
        .click();
    h.run();
}

/// Forty lines, far taller than the smallest window.
fn long_script() -> String {
    let lines: Vec<String> = (1..=40).map(|n| format!("echo step {n}")).collect();
    lines.join("\n")
}

#[test]
fn enter_in_the_command_box_starts_another_line() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Add command").click();
    h.run();
    h.get_by_label_contains("all the lines run as one script");
    type_into(&mut h, "Label", "Build");
    type_into(&mut h, "Command", "npm install");
    h.key_press(Key::Enter);
    h.run();
    h.get_by_role_and_label(Role::TextInput, "Command")
        .type_text("npm run build");
    h.run();
    assert!(fake.actions().is_empty(), "Enter added the command");
    click_last_button(&mut h, "Add command");
    let garden = fake.snapshot().projects[0].id;
    let script = "npm install\nnpm run build".to_string();
    assert_eq!(
        fake.actions(),
        [Action::AddCommand(garden, "Build".into(), script)]
    );
}

#[test]
fn a_long_script_leaves_the_sheet_buttons_on_the_window() {
    let fake = FakeBackend::seeded();
    // Made on another system and never run here, so its run sheet shows
    // all of it to check, with a warning.
    fake.update(|s| s.projects[0].commands[1].line = long_script());
    let s = fake.snapshot();
    let (project, c) = (s.projects[0].id, &s.projects[0].commands[1]);
    // Opened directly: the smallest window has the command's buttons below
    // the fold, where a click can't reach them.
    let sheets = [
        (
            Sheet::RunCommand(run_sheet::Draft::of(project, c)),
            "Run Fetch dependencies",
        ),
        (
            Sheet::EditCommand(command_editor::Draft::of(project, c)),
            "Save command",
        ),
    ];
    for (sheet, button) in sheets {
        let mut h = build(fake.clone(), Box::new(NoPicker), SMALLEST, 1.0, false);
        h.state_mut().view.sheet = sheet;
        h.run_steps(6);
        let r = h.get_by_label(button).rect();
        assert!(r.bottom() <= SMALLEST[1], "{button} ends at {}", r.bottom());
    }
}
