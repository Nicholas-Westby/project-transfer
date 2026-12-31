//! How a command's run stands and how long it has taken, in words. The
//! output panel ends with them, and the history tells the same time. A
//! name in the compact view has a few of them after it.

use super::theme::Palette;
use crate::core::{CommandRun, HowOn, RunClock, RunStatus};
use crate::units::{run_clock, run_time, size};
use egui::{Color32, Response, Ui};
use std::time::Duration;

/// "Running · 25s…", "Copying files (4.2 MB)…", "Waiting to start on
/// Desktop…", "Finished with exit code 0 in 25s400ms · asked by Laptop"
/// and so on. `on` is the computer it runs on when that isn't this one.
pub(super) fn status(run: &CommandRun, on: Option<&str>) -> String {
    if let Some(how) = &run.state {
        return on_for(run, how);
    }
    let took = run.clock.read().map(run_time);
    let ended = match (&run.status, took) {
        (RunStatus::Running, _) => return under_way(run, on, run.clock.read()),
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

/// `status` for right under the run's output, which ends with why a chain
/// failed where a step of it said so.
pub(super) fn status_under(run: &CommandRun, on: Option<&str>) -> String {
    let said = |why: &str| run.lines.last().is_some_and(|l| l.text == why);
    match (&run.status, run.clock.read()) {
        (RunStatus::Failed(why), Some(took)) if said(why) => {
            format!("Failed after {}", run_time(took))
        }
        _ => status(run, on),
    }
}

/// `status` without how long the run has taken so far, for a screen reader
/// with its keyboard on those words: it would read them out every second.
pub(super) fn status_untimed(run: &CommandRun, on: Option<&str>) -> String {
    match (&run.status, &run.state) {
        (RunStatus::Running, Some(how)) => how.words.clone(),
        (RunStatus::Running, None) => under_way(run, on, None),
        _ => status(run, on),
    }
}

/// For one that goes on until it is stopped: how it stands, and how long it
/// has been on or was.
fn on_for(run: &CommandRun, how: &HowOn) -> String {
    let words = &how.words;
    match (run.clock.read().map(run_clock), &run.status) {
        (None, _) => words.clone(),
        (Some(time), RunStatus::Running) => format!("{words} · {time}"),
        (Some(time), _) => format!("{words} · on for {time}"),
    }
}

/// The same in few words, `there` for a run on another computer. What a
/// run is at changes all the time, and the names in a list would move with
/// it. Why one failed can be long, and with the name of who asked there is
/// no room for a code either: `status` has them. That name comes last, as
/// the end is what a row without the room cuts.
pub(super) fn brief(run: &CommandRun, there: bool) -> String {
    if let Some(how) = &run.state {
        return how.words.clone();
    }
    let copies = run.sending.is_some_and(|(done, total)| done < total);
    let ended = match (&run.status, &run.asked_by) {
        (RunStatus::Running, _) if copies && there => return "Sending files…".into(),
        (RunStatus::Running, _) if copies => return "Copying files…".into(),
        (RunStatus::Running, _) if run.waiting && run.gated => {
            return "Waiting for approval…".into();
        }
        (RunStatus::Running, _) if run.waiting => return "Waiting to start…".into(),
        (RunStatus::Running, Some(name)) => return format!("Running for {name}…"),
        (RunStatus::Running, None) => return "Running…".into(),
        (RunStatus::Exited(Some(0)), _) => "Finished".into(),
        (RunStatus::Exited(Some(n)), None) => format!("Failed with exit code {n}"),
        (RunStatus::Exited(None), _) => "Stopped".into(),
        (RunStatus::Exited(Some(_)) | RunStatus::Failed(_), _) => "Failed".into(),
    };
    match &run.asked_by {
        Some(name) => format!("{ended} for {name}"),
        None => ended,
    }
}

/// A sign in place of those words, for a list with no room for them. Each
/// has a shape of its own, so the colour says nothing more.
pub(super) fn sign(run: &CommandRun) -> &'static str {
    match &run.status {
        RunStatus::Running => match &run.state {
            Some(how) if how.look => "!",
            Some(_) => "↻",
            None => "…",
        },
        RunStatus::Exited(Some(0)) => "✓",
        RunStatus::Exited(None) => "■",
        RunStatus::Exited(Some(_)) | RunStatus::Failed(_) => "×",
    }
}

/// The colour of those words, which say it all without it.
pub(super) fn color(run: &CommandRun, pal: Palette) -> Color32 {
    match (&run.status, &run.state) {
        // It is easy to forget that one is on: it stands out until it isn't.
        (RunStatus::Running, Some(how)) if how.look => pal.changed,
        (RunStatus::Running, Some(_)) => pal.route,
        (RunStatus::Exited(Some(0)), _) => pal.added,
        (RunStatus::Exited(Some(_)) | RunStatus::Failed(_), _) => pal.removed,
        (RunStatus::Running | RunStatus::Exited(None), _) => pal.muted(),
    }
}

/// A chain says which step it is at and which time that is, and how long
/// all of it has run: `so_far`.
fn under_way(run: &CommandRun, on: Option<&str>, so_far: Option<Duration>) -> String {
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
    if let Some(so_far) = so_far {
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
    if ui.is_rect_visible(shown.rect) {
        draw_after(ui, next);
    }
}

/// Has the window drawn again as soon as `next` is over.
pub(super) fn draw_after(ui: &Ui, next: Duration) {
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
