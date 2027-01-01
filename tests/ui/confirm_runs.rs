//! Confirm every local run: its box in the editor, and the sheet that asks
//! before each run.

use super::chains::click;
use super::commands::click_last_button;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;

#[test]
fn a_known_script_can_require_confirmation_on_every_run() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.command_runs.clear());
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Edit Install git hooks");
    click(&mut h, "Confirm every local run");
    click_last_button(&mut h, "Save command");
    assert!(matches!(&fake.actions()[..], [Action::EditCommand(_,_,text)] if text.confirm));
    fake.update(|s| s.projects[0].commands[0].confirm = true);
    h.run_ok();
    for _ in 0..2 {
        click(&mut h, "Run Install git hooks");
        h.get_by_label("Run Install git hooks?");
        click(&mut h, "Cancel");
    }
    assert_eq!(fake.actions().len(), 1);
}

/// A transfer can change a script its user chose to confirm each time, and
/// that they chose to is no reason to keep quiet about it.
#[test]
fn a_script_that_changed_is_said_to_have_even_where_each_run_is_confirmed() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.command_runs.clear();
        s.projects[0].commands[0].confirm = true;
    });
    let mut h = ui_harness(fake.clone());
    let run = "Run Install git hooks";
    let changed = "new on this computer or changed since it last ran here";
    click(&mut h, run);
    h.get_by_label_contains("You chose to confirm each run");
    assert!(h.query_by_label_contains(changed).is_none());
    fake.update(|s| s.projects[0].commands[0].line.push_str(" --force"));
    h.run_ok();
    h.get_by_label_contains(changed);
    assert!(h.query_by_label_contains("You chose to confirm").is_none());
}

/// What is said under a box is of that box, in every width.
#[test]
fn the_note_on_hiding_a_script_stands_under_its_own_box() {
    for size in [SIZE, [450., 700.]] {
        let fake = FakeBackend::seeded();
        fake.update(|s| s.command_runs.clear());
        let picker = Box::new(NoPicker);
        let mut h = build(fake, picker, size, 1., false);
        h.run_ok();
        click(&mut h, "Edit Install git hooks");
        let hide = "Hide script from other computers";
        click(&mut h, hide);
        let under = |label: &str| h.get_by_label_contains(label).rect();
        let (hide, note) = (under(hide), under("Its name, description, inputs"));
        let confirm = under("Confirm every local run");
        assert!(hide.bottom() <= note.top(), "{size:?}");
        assert!(note.bottom() <= confirm.top(), "{size:?}");
        assert!(confirm.bottom() <= under("Shows the script before each run").top());
    }
}
