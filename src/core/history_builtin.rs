//! Built-ins do not launch a process. A transfer preview only counts
//! once confirmed. Standalone API transfers have no command row.
use super::control_pull_words::{By, Went};
use super::history::Tracking;
use super::{Core, Outcome, PastRun, RunClock, StateHandle};
use crate::control::commands::Offered;
use crate::control::job::Job;
use crate::control::pull::PullEnd;
use crate::model::{Direction, groups::Row};
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use crate::transfer::{Cancelled, Summary, TransferRequest};

impl PastRun {
    pub(super) fn status(cmd: &Offered) -> Self {
        Self::new(
            cmd.command.project,
            Row::There(cmd.computer, cmd.command.id),
            format!("Control API · On {}", cmd.computer_name),
        )
    }

    pub(super) fn transfer(job: &Job, ui: &StateHandle, clock: &RunClock) -> Option<Tracking> {
        let row = Row::There(job.computer, job.command.as_ref()?.id);
        let source = format!("Control API · On {}", job.computer_name);
        Some(Self::new(job.project, row, source).track(ui, clock))
    }
}

impl Core {
    pub(super) fn track_files(&self, req: &TransferRequest, peer: &str) -> Option<Tracking> {
        let (kind, source) = match req.direction {
            Direction::Push => (PUSH_FILES, format!("You · Push to {peer}")),
            Direction::Pull => (PULL_FILES, format!("You · Pull from {peer}")),
        };
        let id = self
            .ui
            .lock()
            .remote_commands
            .get(&req.peer)?
            .iter()
            .find(|c| c.project == req.project && c.builtin.as_deref() == Some(kind))?
            .id;
        let row = Row::There(req.peer, id);
        let mut run = PastRun::new(req.project, row, source);
        run.parameter(
            "Send everything",
            if req.send_everything { "Yes" } else { "No" },
        );
        Some(run.track_now(&self.ui))
    }
}

impl From<&Went> for Outcome {
    fn from(went: &Went) -> Self {
        match went {
            Went::Ended(_, PullEnd::TimedOut) | Went::Unstarted(_, By::Time) => Self::TimedOut,
            Went::Ended(_, PullEnd::Done(s)) if s.failures.is_empty() => Self::Completed,
            Went::Ended(_, PullEnd::Stopped(_)) => Self::Stopped,
            Went::Unstarted(e, _) if e.is::<Cancelled>() => Self::Stopped,
            _ => Self::Failed,
        }
    }
}

impl From<&anyhow::Result<Summary>> for Outcome {
    fn from(result: &anyhow::Result<Summary>) -> Self {
        match result {
            Ok(s) if s.failures.is_empty() => Self::Completed,
            Err(e) if e.is::<Cancelled>() => Self::Stopped,
            _ => Self::Failed,
        }
    }
}
