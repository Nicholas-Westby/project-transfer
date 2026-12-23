//! How a command's run stands and how long it has taken, in words. The
//! output panel ends with them, and the history tells the same time.

use crate::core::{CommandRun, RunClock, RunStatus};
use crate::units::{run_clock, run_time, size};
use egui::{Response, Ui};
use std::time::Duration;

/// "Running · 25s…", "Copying files (4.2 MB)…", "Waiting to start on
/// Desktop…", "Finished with exit code 0 in 25s400ms · asked by Laptop"
/// and so on. `on` is the computer it runs on when that isn't this one.
pub(super) fn status(run: &CommandRun, on: Option<&str>) -> String {
    let took = run.clock.read().map(run_time);
    let ended = match (&run.status, took) {
        (RunStatus::Running, _) => return under_way(run, on),
        // The reason says it all, and can be long. One that never started
        // took no time.
        (RunStatus::Failed(why), None) => return why.clone(),
        (RunStatus::Failed(why), Some(took)) => return format!("Failed after {took}: {why}"),
        (RunStatus::Exited(Some(n)), None) => format!("Finished with exit code {n}"),
        (RunStatus::Exited(Some(n)), Some(took)) => {
            format!("Finished with exit code {n} in {took}")
        }
        (RunStatus::Exited(None), None) => "Stopped".into(),
        (RunStatus::Exited(None), Some(took)) => format!("Stopped after {took}"),
    };
    match &run.asked_by {
        Some(name) => format!("{ended} · asked by {name}"),
        None => ended,
    }
}

/// A chain says which step it is at and which time that is, and how long
/// all of it has run.
fn under_way(run: &CommandRun, on: Option<&str>) -> String {
    match (on, run.sending) {
        (Some(name), Some((done, total))) if done < total => {
            let (done, total) = (size(done), size(total));
            return format!("Sending files to {name}: {done} of {total}…");
        }
        (Some(name), _) if run.waiting => {
            return match run.gated {
                true => format!("Waiting for approval on {name}…"),
                false => format!("Waiting to start on {name}…"),
            };
        }
        // A run here whose files are being copied in. The count moves a
        // file at a time, so none is shown before the first.
        (None, Some((0, total))) => return format!("Copying files ({})…", size(total)),
        (None, Some((done, total))) => {
            return format!("Copying files: {} of {}…", size(done), size(total));
        }
        _ => {}
    }
    let whose = match (on, &run.asked_by) {
        (Some(name), _) => format!("on {name}"),
        (None, Some(name)) => format!("for {name}"),
        (None, None) => String::new(),
    };
    let mut said = match (&run.at, whose.as_str()) {
        (Some(at), "") => at.clone(),
        (Some(at), whose) => format!("{at} · {whose}"),
        (None, "") => "Running".into(),
        (None, whose) => format!("Running {whose}"),
    };
    if let Some(so_far) = run.clock.read() {
        said.push_str(&format!(" · {}", run_clock(so_far)));
        // It stands after the words for one step, and isn't that step's.
        if run.at.is_some() {
            said.push_str(" in all");
        }
    }
    said + "…"
}

/// Has the window drawn again once `clock`, which the words `shown` tell,
/// is a second further. Nothing is drawn for one that stands still or that
/// is out of sight.
pub(super) fn tick(ui: &Ui, shown: &Response, clock: &RunClock) {
    let Some(next) = clock.next_second() else {
        return;
    };
    if !ui.is_rect_visible(shown.rect) {
        return;
    }
    // Past the second, as egui takes a frame's length off the wait. Never
    // much sooner than a third of a second: a test's frame is a quarter of
    // one, and a wait that comes to nothing keeps its window busy for good.
    let past = Duration::from_millis(50);
    let least = Duration::from_millis(300);
    ui.ctx().request_repaint_after((next + past).max(least));
}

#[cfg(test)]
#[path = "run_status_tests.rs"]
mod tests;
