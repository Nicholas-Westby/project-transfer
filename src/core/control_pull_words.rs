//! How a pull a program asked for went, and the line the activity strip
//! gets for it. The pull itself is in `control_pull.rs`.

use super::Stopped;
use super::net_events::files_word;
use super::state::StateHandle;
use crate::control::commands::Offered;
use crate::control::pull::{Planned, PullEnd};
use crate::control::run::seconds;
use crate::transfer::{Cancelled, Summary};
use crate::units::took as took_time;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// What told a pull to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum By {
    /// This computer's user, in the window.
    Window,
    /// The program's time for the run ran out.
    Time,
    /// The program hung up.
    Leaving,
}

/// Shared between the pull and the request that waits for it. The first
/// reason given stands: a program that leaves once its time ran out
/// still ran out of time.
#[derive(Clone, Default)]
pub(super) struct WhyStopped(Arc<AtomicU8>);

impl WhyStopped {
    pub(super) fn time_ran_out(&self) {
        let _ = self
            .0
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst);
    }

    pub(super) fn program_left(&self) {
        let _ = self
            .0
            .compare_exchange(0, 2, Ordering::SeqCst, Ordering::SeqCst);
    }

    pub(super) fn get(&self) -> By {
        match self.0.load(Ordering::SeqCst) {
            1 => By::Time,
            2 => By::Leaving,
            _ => By::Window,
        }
    }
}

impl By {
    /// How a pull that was writing ended when this stopped it.
    pub(super) fn end(self) -> PullEnd {
        match self {
            By::Time => PullEnd::TimedOut,
            By::Leaving => PullEnd::Stopped("The program stopped waiting for the pull".into()),
            By::Window => PullEnd::Stopped(
                "The pull was cancelled in the Project Transfer window on this computer".into(),
            ),
        }
    }
}

/// Says in the window that a program's pull ended without a word, unless
/// it is told that the pull said how it went. A fault in the pull's task
/// ends it that way, perhaps after it removed things, and the program
/// that asked may have left by then.
pub(super) struct Unsaid {
    ui: StateHandle,
    line: Option<String>,
}

impl Unsaid {
    pub(super) fn of(ui: &StateHandle, cmd: &Offered) -> Unsaid {
        let (project, name) = (&cmd.command.project_name, &cmd.computer_name);
        let line = format!(
            "A program on this computer asked to pull `{project}` from {name}, and the pull \
             stopped unexpectedly here. Whatever it copied, replaced or removed by then stays \
             that way; the log says more (Settings, Open log folder)."
        );
        Unsaid {
            ui: ui.clone(),
            line: Some(line),
        }
    }

    /// The pull said how it went.
    pub(super) fn said(mut self) {
        self.line = None;
    }
}

impl Drop for Unsaid {
    fn drop(&mut self) {
        if let Some(line) = self.line.take() {
            self.ui.warn(line);
        }
    }
}

/// How a pull for a program went.
pub(super) enum Went {
    /// It stopped before it could write anything: why, and what told it
    /// to if it was told.
    Unstarted(anyhow::Error, By),
    /// It got as far as writing, or found nothing to write.
    Ended(Box<Planned>, PullEnd),
}

/// The line for the activity strip, and whether it is a warning.
pub(super) fn told(cmd: &Offered, went: &Went, timeout: Duration) -> (bool, String) {
    let (project, name) = (&cmd.command.project_name, &cmd.computer_name);
    let asked = format!("A program on this computer asked to pull `{project}` from {name}");
    let time = seconds(timeout);
    match went {
        Went::Unstarted(e, by) if e.downcast_ref::<Cancelled>().is_some() => match by {
            By::Time => (
                true,
                format!(
                    "{asked}, and its {time} ran out while the folders were compared. Nothing \
                     was pulled."
                ),
            ),
            By::Leaving => (
                false,
                format!(
                    "{asked}, and stopped waiting while the folders were compared. Nothing was \
                     pulled."
                ),
            ),
            By::Window => (
                false,
                format!("{asked}, which was cancelled here before anything was copied."),
            ),
        },
        Went::Unstarted(e, _) => (
            true,
            format!("{asked}: {}", Stopped::of(e, false).said(name)),
        ),
        Went::Ended(_, PullEnd::TimedOut) => (
            true,
            format!(
                "{asked}, which was stopped when its {time} ran out. What it copied, replaced \
                 or removed by then stays that way."
            ),
        ),
        Went::Ended(_, PullEnd::Stopped(why)) => {
            let end = if why.ends_with(['.', '!', '?']) {
                ""
            } else {
                "."
            };
            (
                true,
                format!(
                    "{asked}, which stopped: {why}{end} What it copied, replaced or removed by \
                     then stays that way."
                ),
            )
        }
        Went::Ended(plan, PullEnd::Done(s)) => done(cmd, plan, s),
    }
}

/// The line for a pull that finished: in short, what its answer says.
fn done(cmd: &Offered, plan: &Planned, s: &Summary) -> (bool, String) {
    let (project, name) = (&cmd.command.project_name, &cmd.computer_name);
    let asked = format!("A program on this computer asked to pull `{project}` from {name}");
    let took = plan.took(s);
    let (removed, in_part, taken) = (took.removed.len(), took.in_part.len(), took.only_here.len());
    let quiet = s.failures.is_empty() && plan.left_out.is_empty();
    let new = match plan.new_project {
        true => " The project is new on this computer.",
        false => "",
    };
    let mut text = match (s.files, removed, in_part) {
        (0, 0, 0) if quiet && plan.differs => {
            format!("{asked}: only empty folders were missing, and are made now.{new}")
        }
        (0, 0, 0) if quiet && plan.new_project => {
            format!("{asked}: there were no files to pull.{new}")
        }
        (0, 0, 0) if quiet && plan.description => format!(
            "{asked}: the files matched already, and `{project}` has the description from \
             {name} now."
        ),
        (0, 0, 0) if quiet => return (false, format!("{asked}: nothing to pull.")),
        (0, 0, 0) => format!("{asked}: nothing was pulled.{new}"),
        // As the answer says it: a pull that only removed things came
        // with no files.
        _ => format!(
            "A program on this computer pulled {} of `{project}` from {name} in {}.",
            match s.files {
                0 => "no files".to_string(),
                n => files_word(n),
            },
            took_time(Duration::from_millis(s.took_ms))
        ),
    };
    match removed {
        0 => {}
        1 => text.push_str(" Removed 1 item."),
        n => text.push_str(&format!(" Removed {n} items.")),
    }
    match in_part {
        0 => {}
        1 => text
            .push_str(" Could not remove 1 folder whole, and some of what was in it may be gone."),
        n => text.push_str(&format!(
            " Could not remove {n} folders whole, and some of what was in them may be gone."
        )),
    }
    // Its user would have been shown these, at the window.
    if taken > 0 {
        let part = match took.only_here.iter().any(|o| o.in_part) {
            true => ", in whole or in part,",
            false => "",
        };
        let them = if taken == 1 { "it" } else { "them" };
        text.push_str(&format!(
            " It replaced or removed {taken}{part} with no record that {name} ever had {them}."
        ));
    }
    for l in &plan.left_out {
        text.push_str(&format!(" Left out folder `{}`: {}", l.name, l.reason));
    }
    if !s.failures.is_empty() {
        text.push_str(&format!(
            " {} could not be copied or removed; open the log folder in Settings to see why.",
            s.failures.len()
        ));
    }
    (!s.failures.is_empty() || taken > 0, text)
}

#[cfg(test)]
#[path = "control_pull_words_tests.rs"]
pub(super) mod tests;
#[cfg(test)]
#[path = "control_pull_took_words_tests.rs"]
mod took_tests;
