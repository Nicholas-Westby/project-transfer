//! The keyboard in the panel under a command's row. What it is on there can
//! go away, some of it by itself. It must not end up on nothing, where the
//! next Tab starts at the top of the window, nor on a button that an Enter
//! meant for the program would press.

use super::chains::click;
use super::compact::H;
use crate::ui_support::a11y::{focused_name, name, nodes};
use crate::ui_support::remote::HOOKS;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::Replies;
use project_transfer::core::{CommandRun, OutputLine, RunClock, RunStatus};
use std::sync::Arc;

const COPY: &str = "Copy output of Install git hooks";
const HIDE: &str = "Hide output of Install git hooks";
/// In the row, which show the output and put it away.
const WORDS: &str = "Finished. Output of Install git hooks";
const FIELD: &str = "Command input for Install git hooks";
const END: &str = "End input for Install git hooks";
const ASKS: &str = "Reply to a prompt";
const OVER: &str = "Finished with exit code 0";

/// A run that has printed `n` lines, and reads answers while it goes on.
fn run(n: usize, status: RunStatus) -> CommandRun {
    let on = status == RunStatus::Running;
    CommandRun {
        lines: (0..n)
            .map(|i| OutputLine::new(false, format!("line {i}")))
            .collect(),
        status,
        input: on.then(|| Replies::new(std::io::sink())),
        ..CommandRun::started(None)
    }
}

fn window(run: CommandRun) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.command_runs.clear();
        s.command_runs.insert(HOOKS, run);
    });
    let h = build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false);
    (fake, h)
}

fn change(fake: &FakeBackend, h: &mut H, to: impl FnOnce(&mut CommandRun)) {
    fake.update(|s| to(s.command_runs.get_mut(&HOOKS).unwrap()));
    h.run_ok();
}

/// Ends the run by itself, as its program does.
fn end(run: &mut CommandRun) {
    (run.status, run.input) = (RunStatus::Exited(Some(0)), None);
}

fn on(h: &mut H, of: &str) {
    let found = nodes(h).into_iter().find(|n| name(n) == of);
    found.unwrap_or_else(|| panic!("no {of}")).focus();
    h.run_ok();
    assert_eq!(focused_name(h), of);
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

#[test]
fn copying_an_output_leaves_the_keyboard_on_its_button() {
    let (_, mut h) = window(run(3, RunStatus::Exited(Some(0))));
    on(&mut h, COPY);
    press(&mut h, Key::Enter);
    h.get_by_label("Copied.");
    assert_eq!(focused_name(&h), COPY);
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), HIDE);
}

#[test]
fn a_run_that_ends_leaves_the_keyboard_on_its_copy_button() {
    let (fake, mut h) = window(run(3, RunStatus::Running));
    on(&mut h, COPY);
    change(&fake, &mut h, end);
    assert_eq!(focused_name(&h), COPY);
}

/// Hide output is at the end of what it hides, and the words over it.
#[test]
fn the_keyboard_goes_from_hide_to_the_words_that_show_it_again() {
    let (_, mut h) = window(run(60, RunStatus::Exited(Some(0))));
    on(&mut h, HIDE);
    for shows in [false, true, false, true] {
        press(&mut h, Key::Enter);
        assert_eq!(focused_name(&h), WORDS);
        assert_eq!(h.query_by_label(HIDE).is_some(), shows);
        let strip = h.get_by_role_and_label(Role::Button, "Activity").rect();
        let at = h.get_by_label(WORDS).rect();
        let seen = at.top() > 60.0 && at.bottom() < strip.top() - 8.0;
        assert!(seen, "at {at:?}, over {strip:?}");
    }
}

/// An answer's last Enter can come after the program is done, and Run is
/// the button nearest to the field.
#[test]
fn a_run_that_ends_under_the_reply_field_leaves_the_keyboard_on_how_it_went() {
    let (fake, mut h) = window(run(3, RunStatus::Running));
    on(&mut h, FIELD);
    change(&fake, &mut h, end);
    assert_eq!(focused_name(&h), OVER);
    press(&mut h, Key::Enter);
    press(&mut h, Key::Space);
    assert_eq!(focused_name(&h), OVER);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), COPY);
    // Once the keyboard is off them, they are words like any others.
    h.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
    h.run_ok();
    assert_ne!(focused_name(&h), OVER);
}

#[test]
fn ending_the_input_leaves_the_keyboard_on_the_words_for_that() {
    let (fake, mut h) = window(run(3, RunStatus::Running));
    on(&mut h, END);
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), "Input ended");
    change(&fake, &mut h, end);
    assert_eq!(focused_name(&h), OVER);
}

/// What was being typed was for the step before.
#[test]
fn the_next_step_of_a_chain_does_not_get_the_keyboard_in_its_reply_field() {
    let (fake, mut h) = window(run(3, RunStatus::Running));
    on(&mut h, FIELD);
    change(&fake, &mut h, |run| {
        run.input = Some(Replies::new(std::io::sink()));
    });
    assert_eq!(focused_name(&h), ASKS);
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), FIELD);
}

/// Another computer can start one at any time.
#[test]
fn a_new_run_leaves_the_keyboard_on_hide() {
    let (fake, mut h) = window(run(3, RunStatus::Exited(Some(0))));
    on(&mut h, HIDE);
    change(&fake, &mut h, |run| {
        *run = CommandRun::started(Some("Laptop".into()));
    });
    assert_eq!(focused_name(&h), HIDE);
}

/// A screen reader would read the time out every second.
#[test]
fn a_new_run_takes_the_keyboard_from_copy_to_words_without_a_clock() {
    let (fake, mut h) = window(run(3, RunStatus::Exited(Some(0))));
    on(&mut h, COPY);
    change(&fake, &mut h, |run| {
        *run = CommandRun::started(Some("Laptop".into()));
        run.clock = RunClock::default();
        run.clock.start();
    });
    assert_eq!(focused_name(&h), "Running for Laptop…");
}

/// A click has the keyboard nowhere in the panel, before and after.
#[test]
fn a_click_on_hide_moves_no_keyboard() {
    let (_, mut h) = window(run(3, RunStatus::Exited(Some(0))));
    click(&mut h, HIDE);
    h.get_by_label(WORDS);
    assert_eq!(focused_name(&h), "");
}
