//! A command's runs of this session: what was supplied stays out of sight
//! until asked for, and clearing them asks first.

use super::chains::click;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::remote::{self, DESKTOP, HOOKS, TOKEN};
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

/// The sheet covers the page that says whose the command is, and another
/// project can have one of the same name there.
#[test]
fn the_history_of_a_command_there_names_its_project_and_its_computer() {
    for in_list in [false, true] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            remote::offered(s, "./token.sh");
            let row = Row::There(DESKTOP, TOKEN);
            let run = PastRun::new(s.projects[0].id, row, "You".into());
            let id = run.id;
            s.history.start(run);
            s.history
                .print(id, &OutputLine::new(false, "tok_4711"), false);
        });
        let mut h = ui_harness(fake);
        let mut row = "History of API token on Desktop Swift Heron";
        if in_list {
            click(&mut h, "2 remote commands");
            row = "History of API token in garden-planner on Desktop Swift Heron";
        }
        click(&mut h, row);
        h.get_by_label("Run history for API token in garden-planner on Desktop Swift Heron");
        h.get_by_label_contains("Show output for run 1")
            .click_accesskit();
        h.run_ok();
        h.get_by_label("Output of API token in garden-planner on Desktop Swift Heron");
    }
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

/// Another computer can have a command run again and again. Each of those
/// runs would push the list down from under the pointer.
#[test]
fn newer_runs_wait_until_their_user_asks_for_them() {
    let fake = FakeBackend::seeded();
    fake.update(remote::history);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "History of Install git hooks");
    let inputs = "Show inputs for run 2";
    let before = h.get_by_label_contains(inputs).rect();
    for _ in 0..2 {
        fake.update(|s| {
            let source = "Requested by Laptop Quiet Finch".into();
            let mut run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), source);
            run.parameter("INPUT_VERSION", "v2.3.2");
            s.history.start(run);
        });
        h.run_ok();
    }
    let still = h.get_by_label_contains(inputs).rect();
    assert!(
        (still.min - before.min).length() < 0.1,
        "{still:?} {before:?}"
    );
    assert!(h.query_by_label_contains("inputs for run 4").is_none());
    // The button goes with what it did, and the keyboard on to the newest.
    h.get_by_label("Show 2 newer runs").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert!(h.query_by_label_contains("newer run").is_none());
    let newest = focused_name(&h);
    assert!(newest.starts_with("Show inputs for run 4"), "{newest}");
    let after = h.get_by_label_contains(inputs).rect();
    assert!(after.top() > before.top() + 100.0, "{after:?} {before:?}");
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
