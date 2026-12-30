//! The line under what a command printed: how its run stands, and what can
//! be done with the output, beside that or under it.

use super::chains::click;
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::remote::HOOKS;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::Rect;
use egui::accesskit::Live;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{CommandRun, OutputLine, RunClock, RunStatus};
use project_transfer::ui::App;
use std::sync::Arc;
use std::time::Duration;

type Window = Harness<'static, App>;

const COPY: &str = "Copy output of Install git hooks";
const HIDE: &str = "Hide output of Install git hooks";
const ENDED: &str = "Finished with exit code 0 in 5s920ms · asked by Desktop";

fn run(status: RunStatus, asked_by: Option<&str>) -> CommandRun {
    let line = |n| OutputLine::new(false, format!("line {n}"));
    CommandRun {
        status,
        clock: RunClock::at(Duration::from_millis(5920)),
        lines: (0..40).map(line).collect(),
        ..CommandRun::started(asked_by.map(str::to_string))
    }
}

/// A window `wide` points wide. The smallest one is 900 of them, or 750 at
/// 120% text, 692 at 130%, 600 at 150% and 450 at 200%.
fn sized(wide: f32) -> [f32; 2] {
    [wide, wide / 1.5]
}

fn window(size: [f32; 2], run: CommandRun) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    let theirs = run.asked_by.is_some();
    fake.update(|s| {
        s.command_runs.clear();
        s.command_runs.insert(HOOKS, run);
    });
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    h.run_ok();
    // Another computer's run opens nothing by itself.
    if theirs {
        let words = nodes(&h).into_iter().map(|n| name(&n));
        let words = words.filter(|n| n.ends_with(". Output of Install git hooks"));
        let words = words.last().expect("the words on the run");
        click(&mut h, &words);
    }
    (fake, h)
}

fn at(h: &Window, name: &str) -> Rect {
    h.get_by_label(name).rect()
}

/// The words had what the buttons left of the line, in the end a letter to
/// each, and the buttons stuck out of the panel.
#[test]
fn the_buttons_go_under_words_that_have_no_room_beside_them() {
    for (wide, beside, lines) in [
        (1100.0, true, 1.0),
        (750.0, false, 1.0),
        (692.0, false, 1.0),
        (600.0, false, 2.0),
        (450.0, false, 4.0),
    ] {
        let ended = run(RunStatus::Exited(Some(0)), Some("Desktop"));
        let (_, h) = window(sized(wide), ended);
        let (said, copy) = (at(&h, ENDED), at(&h, COPY));
        let place = format!("{copy:?} by {said:?} at {wide}");
        assert_eq!(copy.top() < said.bottom(), beside, "{place}");
        assert!(said.height() < lines * 16.0, "{place}");
        // The part ends short of the panel's edge, for its bar.
        let part = at(&h, "Output of Install git hooks");
        for button in [copy, at(&h, HIDE)] {
            let within = button.left() >= part.left() && button.right() < part.right() + 15.0;
            assert!(within, "{button:?} by {part:?} at {wide}");
        }
    }
}

#[test]
fn a_long_failure_goes_on_beside_the_buttons_of_a_wide_window() {
    let why = "could not start the shell, as the folder is on a drive that isn't there. ";
    let failed = run(RunStatus::Failed(why.repeat(3)), None);
    let (_, h) = window(SIZE, failed);
    let said = h.get_by_label_contains("Failed after 5s920ms: ").rect();
    let copy = at(&h, COPY);
    let place = format!("{copy:?} by {said:?}");
    assert!(
        said.height() > 20.0 && said.right() < copy.left(),
        "{place}"
    );
    assert!(copy.top() < said.top() + 10.0, "{place}");
}

/// What it is at can be a few letters now and a long name a moment later.
#[test]
fn the_steps_of_a_chain_dont_move_the_buttons() {
    let (fake, mut h) = window(sized(780.0), run(RunStatus::Running, None));
    let places = [
        "Running 1 Fetch",
        "Running 2.1 Test everything again, try 2 of 3",
    ]
    .map(|step| {
        fake.update(|s| s.command_runs.get_mut(&HOOKS).unwrap().at = Some(step.into()));
        h.run_ok();
        h.get_by_label_contains(step);
        at(&h, COPY)
    });
    assert_eq!(places[0], places[1]);
}

/// Nothing else shows that the click did anything. What was clicked stays
/// where it is, under the pointer.
#[test]
fn copy_output_says_that_it_copied_and_moves_nothing() {
    // At 900 the words would just fit beside the buttons without it.
    for wide in [1100.0, 900.0, 600.0, 450.0] {
        let ended = run(RunStatus::Exited(Some(0)), Some("Desktop"));
        let (_, mut h) = window(sized(wide), ended);
        let places = |h: &Window| [ENDED, COPY, HIDE].map(|name| at(h, name));
        let before = places(&h);
        assert!(h.query_by_label("Copied.").is_none());
        click(&mut h, COPY);
        let said = h.get_by_label("Copied.").accesskit_node().live();
        assert_eq!(said, Live::Polite);
        assert_eq!(places(&h), before, "at {wide}");
        // Another app can have put something else on the clipboard by now.
        h.input_mut().focused = false;
        h.run_ok();
        h.input_mut().focused = true;
        h.run_ok();
        assert!(h.query_by_label("Copied.").is_none());
    }
}

#[test]
fn only_the_output_copied_last_says_so() {
    let (fake, mut h) = window(SIZE, run(RunStatus::Exited(Some(0)), None));
    fake.update(|s| {
        let other = s.projects[0].commands[1].id;
        let ended = run(RunStatus::Exited(Some(0)), None);
        s.command_runs.insert(other, ended);
    });
    h.run_ok();
    let other = "Copy output of Fetch dependencies";
    for button in [COPY, other] {
        click(&mut h, button);
        let said = at(&h, "Copied.");
        let beside = |b: &str| at(&h, b).y_range().contains(said.center().y);
        assert!(beside(button), "{said:?} for {button}");
    }
    // A new run has printed something else.
    fake.update(|s| {
        let other = s.projects[0].commands[1].id;
        let ended = run(RunStatus::Exited(Some(0)), None);
        s.command_runs.insert(other, ended);
    });
    h.run_ok();
    assert!(h.query_by_label("Copied.").is_none());
}
