//! A command's runs of this session: what was supplied stays out of sight
//! until asked for, and clearing them asks first.

use super::chains::click;
use crate::ui_support::remote::{self, HOOKS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, OutputLine, PastRun};
use project_transfer::model::groups::Row;
use project_transfer::ui::Backend;

#[test]
fn local_history_hides_inputs_and_requires_confirmation_to_clear_just_one_row() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h.get_by_label("Run history for Install git hooks");
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("INPUT_VERSION = v2.3.1");
    h.get_by_label_contains("Hide inputs for run 2")
        .click_accesskit();
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.input_mut().focused = false;
    h.run_ok();
    h.input_mut().focused = true;
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    click(&mut h, "Clear history");
    assert!(fake.actions().is_empty());
    click(&mut h, "Clear these runs");
    let p = fake.snapshot().projects[0].id;
    assert_eq!(fake.actions(), [Action::ClearHistory(p, Row::Here(HOOKS))]);
}

#[test]
fn the_keyboard_stays_with_the_question_before_a_history_is_cleared() {
    use egui_kittest::kittest::NodeT;
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    let focused = |h: &egui_kittest::Harness<'static, project_transfer::ui::App>, name: &str| {
        let on = h.get_by_label(name).accesskit_node().is_focused();
        assert!(on, "the keyboard is not on {name}");
    };
    // Each of these buttons takes the place of the one pressed.
    h.get_by_label("Clear history").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Keep history");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    focused(&h, "Clear history");
    assert!(fake.actions().is_empty());
}

#[test]
fn inputs_shown_when_the_window_was_minimized_are_hidden_once_it_is_back() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    h.get_by_label_contains("Show inputs for run 2")
        .click_accesskit();
    h.run_ok();
    h.get_by_label_contains("INPUT_VERSION = v2.3.1");
    // No frame is drawn while the window is minimized: the first one after
    // hears that the keyboard left and that it is back, both at once.
    let events = [false, true].map(egui::Event::WindowFocused);
    h.input_mut().events.extend(events);
    h.run_ok();
    assert!(h.query_by_label_contains("v2.3.1").is_none());
    h.get_by_label_contains("Show inputs for run 2");
    assert!(fake.actions().is_empty());
}

/// Beside who asked for the run or, where that name is long, under it.
#[test]
fn the_buttons_of_a_run_stay_side_by_side() {
    for name in [
        "Desk",
        "Studio Computer Amber Otter",
        "Managed’s Virtual Machine Swift Wombat",
    ] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            for inputs in [1, 0] {
                let source = format!("Requested by {name}");
                let mut run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), source);
                for _ in 0..inputs {
                    run.parameter("INPUT_VERSION", "v2.3.1");
                }
                let id = run.id;
                s.history.start(run);
                let line = OutputLine::new(false, "Fetching hooks");
                s.history.print(id, &line, false);
            }
        });
        let mut h = ui_harness(fake);
        click(&mut h, "History of Install git hooks");
        let middle = |of: &str| h.get_by_label_contains(of).rect().center().y;
        for (left, right) in [
            ("Show inputs for run 1", "Show output for run 1"),
            ("No inputs", "Show output for run 2"),
        ] {
            let off = middle(left) - middle(right);
            assert!(off.abs() < 1.0, "{left} is {off} beside {right}, {name}");
        }
    }
}
