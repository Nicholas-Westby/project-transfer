//! Commands of several lines: typed into the command box, which says they
//! run as one script, and long ones leaving each sheet's buttons on the
//! window.

use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::ui::{App, Backend, Sheet, add_command, command_editor, run_sheet};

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
        [Action::AddCommand(
            garden,
            CommandText::new("Build", script)
        )]
    );
}

#[test]
fn a_long_script_and_description_leave_the_sheet_buttons_on_the_window() {
    let fake = FakeBackend::seeded();
    // With three values to ask for, each in a box of its own.
    let line = format!(
        "{}\necho $INPUT_NOTES $INPUT_TAG $INPUT_TARGET",
        long_script()
    );
    // Past what can be typed: the other computer's copy comes as it is.
    let description = "A sentence that says what it is for. ".repeat(60);
    // Made on another system and never run here, so its run sheet shows
    // all of it to check, with a warning.
    fake.update(|s| {
        let c = &mut s.projects[0].commands[1];
        c.line = line.clone();
        c.description = description.clone();
    });
    let s = fake.snapshot();
    let (project, c) = (s.projects[0].id, &s.projects[0].commands[1]);
    let mut add = add_command::Draft::new(project);
    add.text = CommandText {
        confirm: false,
        minimum_s: None,
        local: Default::default(),
        label: "Release".into(),
        line,
        description,
        types: Vec::new(),
    };
    // Opened directly: the smallest window has the command's buttons below
    // the fold, where a click can't reach them.
    let sheets = [
        ("Run", Sheet::RunCommand(run_sheet::Draft::of(project, c))),
        (
            "Edit",
            Sheet::EditCommand(command_editor::Draft::of(project, c)),
        ),
        ("Add", Sheet::AddCommand(add)),
    ];
    let mut off = Vec::new();
    for (name, sheet) in sheets {
        let mut h = build(fake.clone(), Box::new(NoPicker), SMALLEST, 1.0, false);
        h.state_mut().view.sheet = sheet;
        h.run_steps(6);
        // Beside the sheet's confirm button, and only on the sheet.
        let bottom = h.get_by_label("Cancel").rect().bottom();
        if bottom > SMALLEST[1] {
            off.push(format!("{name} sheet's buttons end at {bottom}"));
        }
    }
    assert!(off.is_empty(), "{off:?}");
}
