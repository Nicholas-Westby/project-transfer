//! How long a run takes, in the window: a clock while it goes on, for
//! which the window is drawn again by itself, and its time once it ended.

use super::chains::click;
use crate::ui_support::remote::{DESKTOP, HOOKS, TOKEN};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::ViewportId;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{CommandRun, Outcome, PastRun, RunClock, RunStatus, UiState};
use project_transfer::model::groups::Row;
use project_transfer::ui::App;
use std::time::Duration;

type Window = Harness<'static, App>;

/// The window with no run in it but what `set` adds, once it is at rest.
fn window(set: impl FnOnce(&mut UiState)) -> Window {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.command_runs.clear();
        set(s);
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    assert!(h.run_ok().is_some(), "it keeps asking to be drawn");
    h
}

/// When it wants to be drawn again if nobody touches it.
pub(super) fn next(h: &mut Window) -> Duration {
    h.step();
    let out = h.output().viewport_output.get(&ViewportId::ROOT);
    out.expect("the window's own output").repaint_delay
}

fn counting() -> RunClock {
    let clock = RunClock::default();
    clock.start();
    clock
}

fn run(clock: RunClock, status: RunStatus) -> CommandRun {
    CommandRun {
        clock,
        status,
        ..CommandRun::started(None)
    }
}

/// Scrolls to the one line with `text`, as only what is in sight has to
/// move on.
fn see(h: &mut Window, text: &str) {
    // The words in the command's row, over the output, begin the same.
    let line = h.get_all_by_label_contains(text).last();
    line.expect(text).scroll_to_me();
    h.run_ok();
}

/// The one line that starts with `start`.
fn line(h: &Window, start: &str) -> String {
    let node = h.get_by_label_contains(start);
    node.accesskit_node().value().expect("its text")
}

#[test]
fn a_running_clock_moves_on_by_itself() {
    let clock = counting();
    let runs = run(clock.clone(), RunStatus::Running);
    let mut h = window(|s| {
        s.command_runs.insert(HOOKS, runs);
    });
    see(&mut h, "Running · ");
    let first = line(&h, "Running · ");
    // A little past the next second, and not many times before that.
    let wait = next(&mut h);
    let soon = Duration::from_millis(50)..=Duration::from_millis(1_050);
    assert!(soon.contains(&wait), "{wait:?}");
    std::thread::sleep(clock.next_second().unwrap() + Duration::from_millis(10));
    h.step();
    assert_ne!(line(&h, "Running · "), first);
}

#[test]
fn nothing_is_drawn_again_for_a_time_that_stands_still() {
    let idle = next(&mut window(|_| {}));
    let took = RunClock::at(Duration::from_millis(325_400));
    for (clock, status, said) in [
        // It waits its turn, or has ended.
        (RunClock::default(), RunStatus::Running, "Running…"),
        (
            took.clone(),
            RunStatus::Exited(Some(0)),
            "Finished with exit code 0 in 5m25s400ms",
        ),
        (took, RunStatus::Exited(None), "Stopped after 5m25s400ms"),
    ] {
        let mut h = window(|s| {
            s.command_runs.insert(HOOKS, run(clock, status));
        });
        see(&mut h, said);
        assert_eq!(next(&mut h), idle, "{said}");
    }
}

/// Nor has one that the page is scrolled away from.
#[test]
fn a_clock_under_the_edge_of_the_window_costs_nothing() {
    let idle = next(&mut window(|_| {}));
    let mut h = window(|s| {
        // The page doesn't move to a run for someone else.
        let mut going = run(counting(), RunStatus::Running);
        going.asked_by = Some("Laptop".into());
        let text = |n| project_transfer::core::OutputLine::new(false, format!("line {n}"));
        going.lines = (0..60).map(text).collect();
        s.command_runs.insert(HOOKS, going);
    });
    // The words in the row have no clock.
    assert_eq!(next(&mut h), idle);
    click(&mut h, "Running for Laptop… Output of Install git hooks");
    let said = h.get_by_label_contains("Running for Laptop · ").rect();
    assert!(said.top() > h.ctx.content_rect().bottom(), "{said:?}");
    assert_eq!(next(&mut h), idle);
    see(&mut h, "Running for Laptop · ");
    assert!(next(&mut h) < Duration::from_secs(2));
}

/// Output that is out of sight has no clock to move.
#[test]
fn a_run_that_nobody_sees_costs_nothing() {
    let idle = next(&mut window(|_| {}));
    let mut h = window(|s| {
        let runs = run(counting(), RunStatus::Running);
        s.remote_runs
            .insert((DESKTOP, s.projects[0].id, TOKEN), runs);
        // A project that isn't the one shown.
        let elsewhere = s.projects[1].commands.first().map(|c| c.id);
        let id = elsewhere.unwrap_or_else(uuid::Uuid::new_v4);
        s.command_runs
            .insert(id, run(counting(), RunStatus::Running));
    });
    assert_eq!(next(&mut h), idle);
}

#[test]
fn the_history_tells_the_time_of_each_run() {
    let mut h = window(|s| {
        let p = s.projects[0].id;
        for (at_ms, clock, outcome) in [
            (
                1_000,
                RunClock::at(Duration::from_millis(325_400)),
                Outcome::Exited(0),
            ),
            // It never started, so it took no time.
            (2_000, RunClock::default(), Outcome::Failed),
            (3_000, counting(), Outcome::Running),
        ] {
            let mut run = PastRun::new(p, Row::Here(HOOKS), "You".into());
            (run.at_ms, run.clock) = (at_ms, clock);
            let id = run.id;
            s.history.start(run);
            s.history.finish(id, outcome);
        }
    });
    click(&mut h, "History of Install git hooks");
    h.get_by_label("5m25s400ms");
    let times = h.query_all_by_label_contains("ms").count();
    assert_eq!(times, 1, "one that never started has no time");
    // The one still going counts, also in here.
    let wait = next(&mut h);
    assert!(wait <= Duration::from_millis(1_050), "{wait:?}");
}
