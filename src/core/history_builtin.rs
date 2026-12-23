//! Built-ins do not launch a process. A transfer preview only counts
//! once confirmed. Standalone API transfers have no command row. A run says
//! who started it: which computers it goes between, the history says once,
//! above them all.
use super::control_pull_words::{By, Went};
use super::history_tracking::Tracking;
use super::{Core, Outcome, PastRun, RunClock, StateHandle, Stopped};
use crate::control::commands::Offered;
use crate::control::job::Job;
use crate::control::pull::PullEnd;
use crate::model::{CommandId, Direction, InstanceId, groups::Row};
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use crate::transfer::{Cancelled, Summary, TransferRequest};

impl PastRun {
    pub(super) fn status(cmd: &Offered) -> Self {
        let row = Row::There(cmd.computer, cmd.command.id);
        Self::new(cmd.command.project, row, "Control API".into())
    }

    pub(super) fn transfer(job: &Job, ui: &StateHandle, clock: &RunClock) -> Option<Tracking> {
        let row = Row::There(job.computer, job.command.as_ref()?.id);
        Some(Self::new(job.project, row, "Control API".into()).track(ui, clock))
    }
}

impl Core {
    /// Who starts `cmd` of `peer`'s in this window, and `on` which computer
    /// it runs. One the app has built in reads both computers.
    pub(super) fn started_here(&self, peer: InstanceId, cmd: CommandId, on: &str) -> String {
        let s = self.ui.lock();
        let known = s.remote_commands.get(&peer);
        let c = known.and_then(|all| all.iter().find(|c| c.id == cmd));
        match c.is_some_and(|c| c.builtin.is_some()) {
            true => "You".into(),
            false => format!("You · On {on}"),
        }
    }

    pub(super) fn track_files(&self, req: &TransferRequest) -> Option<Tracking> {
        Some(self.files_run(req)?.track_now(&self.ui))
    }

    /// Lists a transfer that the other computer's user didn't approve, as
    /// one that a program asks for is listed. It never started, so it
    /// took no time.
    pub(super) fn list_unapproved(&self, req: &TransferRequest, e: &anyhow::Error) {
        let stopped = Stopped::of(e, false);
        if stopped.unapproved.is_some()
            && let Some(run) = self.files_run(req)
        {
            let run = run.track(&self.ui, &RunClock::default());
            run.print(true, stopped.said(&self.peer_name(req.peer)));
            run.finish(Outcome::Failed);
        }
    }

    /// `req` as a run of the file command it goes by, if there is one.
    fn files_run(&self, req: &TransferRequest) -> Option<PastRun> {
        let kind = match req.direction {
            Direction::Push => PUSH_FILES,
            Direction::Pull => PULL_FILES,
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
        let mut run = PastRun::new(req.project, row, "You".into());
        run.parameter(
            "Send everything",
            if req.send_everything { "Yes" } else { "No" },
        );
        Some(run)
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
