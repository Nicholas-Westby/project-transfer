//! Recent runs are private to this window. Keep parameters out of Debug,
//! the log, backups and the wire, and share them across frame snapshots.
use super::{RunClock, RunStatus, StateHandle, chain_run::ChainRun, remote_calls::RemoteAsk};
use crate::model::{CommandId, InstanceId, ProjectId, groups::Row};
use crate::run_files::RunFolder;
use crate::transfer::projects::now_ms;
use std::collections::VecDeque;
use std::sync::Arc;
use uuid::Uuid;

const PER_COMMAND: usize = 50;
const TOTAL: usize = 512;
const BYTES: usize = 64 * 1024;

#[derive(Clone, Default)]
pub struct History(Arc<VecDeque<Arc<PastRun>>>);

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("count", &self.0.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Exited(i32),
    Stopped,
    Failed,
    TimedOut,
    Completed,
}

impl From<&RunStatus> for Outcome {
    fn from(s: &RunStatus) -> Self {
        match s {
            RunStatus::Running => Self::Running,
            RunStatus::Exited(Some(code)) => Self::Exited(*code),
            RunStatus::Exited(None) => Self::Stopped,
            RunStatus::Failed(_) => Self::Failed,
        }
    }
}

#[derive(Clone)]
pub struct PastRun {
    pub id: Uuid,
    pub project: ProjectId,
    pub row: Row,
    pub source: String,
    pub at_ms: i64,
    /// How long it has gone on, or took. Whatever else shows the run
    /// shares it.
    pub clock: RunClock,
    pub outcome: Outcome,
    pub parameters: Vec<(String, String)>,
    pub truncated: bool,
    room: usize,
}

impl PastRun {
    pub fn new(project: ProjectId, row: Row, source: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            project,
            row,
            source,
            at_ms: now_ms(),
            clock: RunClock::default(),
            outcome: Outcome::Running,
            parameters: vec![],
            truncated: false,
            room: BYTES,
        }
    }

    pub fn parameter(&mut self, key: &str, value: &str) {
        // Bound the allocation overhead of many tiny inputs as well.
        let need = key.len() + value.len() + 64;
        if self.truncated || need > self.room {
            self.truncated = true;
            return;
        }
        self.room -= need;
        self.parameters.push((key.into(), value.into()));
    }

    /// Supplied inputs before merging the host's environment. Never
    /// retain a temporary path or the contents of an uploaded file.
    pub(super) fn here(
        project: ProjectId,
        command: CommandId,
        source: String,
        inputs: &[(String, String)],
        folder: Option<&RunFolder>,
    ) -> Self {
        let mut run = Self::new(project, Row::Here(command), source);
        let files = folder.map(RunFolder::files).unwrap_or_default();
        for (k, v) in inputs {
            if !files.iter().any(|f| f.var == *k) {
                run.parameter(k, v);
            }
        }
        for file in files {
            run.parameter(&file.var, &file.name);
        }
        run
    }

    pub(super) fn remote(ask: &RemoteAsk, source: String) -> Self {
        let row = Row::There(ask.peer, ask.run.command);
        let mut run = Self::new(ask.run.project, row, source);
        for (k, v) in &ask.run.inputs {
            if !ask.files.iter().any(|f| f.var == *k) {
                run.parameter(k, v);
            }
        }
        for file in &ask.files {
            run.parameter(&file.var, &file.name);
        }
        run
    }

    pub(super) fn chain(c: &ChainRun) -> Self {
        let mut run = Self::new(c.project.id, Row::Here(c.id), c.source());
        for ((n, step), args) in c.steps.numbered().into_iter().zip(&c.args) {
            let inputs = crate::command_inputs::inputs(&step.command.line);
            let named = |key: &str| inputs.iter().any(|i| i.var == key);
            for (var, value) in &args.values {
                if named(var) && !args.files.iter().any(|(key, _)| key == var) {
                    run.parameter(&crate::chain::key(&n, var), value);
                }
            }
            for (var, paths) in &args.files {
                if !named(var) {
                    continue;
                }
                for path in paths {
                    if let Some(name) = path.file_name() {
                        run.parameter(&crate::chain::key(&n, var), &name.to_string_lossy());
                    }
                }
            }
        }
        run
    }

    /// Keeps it in the history from now on, with the time that `clock`
    /// counts.
    pub(super) fn track(self, ui: &StateHandle, clock: &RunClock) -> Tracking {
        let run = Self {
            clock: clock.clone(),
            ..self
        };
        let id = run.id;
        ui.update(|s| s.history.start(run));
        Tracking {
            ui: ui.clone(),
            id,
            clock: clock.clone(),
            outcome: Outcome::Stopped,
        }
    }

    /// The same for a run that starts as it is asked for.
    pub(super) fn track_now(self, ui: &StateHandle) -> Tracking {
        let clock = RunClock::default();
        clock.start();
        self.track(ui, &clock)
    }
}

impl History {
    pub fn recent(&self, project: ProjectId, row: Row) -> impl Iterator<Item = &PastRun> {
        self.0
            .iter()
            .map(Arc::as_ref)
            .filter(move |r| (r.project, r.row) == (project, row))
    }

    pub fn start(&mut self, run: PastRun) {
        let all = Arc::make_mut(&mut self.0);
        let mut count = 0;
        all.retain(|r| {
            if (r.project, r.row) != (run.project, run.row) {
                return true;
            }
            count += 1;
            count < PER_COMMAND
        });
        all.push_front(Arc::new(run));
        all.truncate(TOTAL);
    }

    pub fn finish(&mut self, id: Uuid, outcome: Outcome) {
        if let Some(run) = Arc::make_mut(&mut self.0).iter_mut().find(|r| r.id == id) {
            let run = Arc::make_mut(run);
            run.outcome = outcome;
        }
    }

    pub(super) fn clear(&mut self, project: ProjectId, row: Row) {
        Arc::make_mut(&mut self.0).retain(|r| (r.project, r.row) != (project, row));
    }

    /// The local project can take on its peer's ID upon the first transfer.
    pub(super) fn follow_link(&mut self, old: ProjectId, now: ProjectId) {
        for run in Arc::make_mut(&mut self.0) {
            if run.project == old && matches!(run.row, Row::Here(_)) {
                Arc::make_mut(run).project = now;
            }
        }
    }

    pub(super) fn forget(&mut self, peer: InstanceId) {
        Arc::make_mut(&mut self.0).retain(|r| !matches!(r.row, Row::There(id,_) if id==peer));
    }
}

/// Dropping a request on timeout or disconnect still closes its own entry,
/// even if another run has since taken the same output panel.
pub(super) struct Tracking {
    ui: StateHandle,
    id: Uuid,
    clock: RunClock,
    outcome: Outcome,
}

impl Tracking {
    pub fn finish(mut self, outcome: Outcome) {
        self.outcome = outcome;
    }
}

impl Drop for Tracking {
    fn drop(&mut self) {
        // Does nothing where the run said itself how long it took.
        self.clock.end(None);
        self.ui.update(|s| s.history.finish(self.id, self.outcome));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_independent_and_old_snapshots_do_not_change() {
        let (p, c, peer) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let (here, there) = (Row::Here(c), Row::There(peer, c));
        let mut h = History::default();
        let mut run = PastRun::new(p, there, "You".into());
        let id = run.id;
        run.parameter("INPUT_NOTE", "private words");
        run.parameter("INPUT_BIG", &"x".repeat(BYTES));
        h.start(run);
        assert!(!format!("{h:?}").contains("private words"));
        let old = h.clone();
        h.finish(id, Outcome::Failed);
        assert_eq!(
            old.recent(p, there).next().unwrap().outcome,
            Outcome::Running
        );
        let r = h.recent(p, there).next().unwrap();
        assert_eq!(r.outcome, Outcome::Failed);
        assert!(r.truncated);
        assert_eq!(r.parameters.len(), 1);
        for i in 0..=PER_COMMAND {
            h.start(PastRun::new(p, here, i.to_string()));
        }
        let all: Vec<_> = h.recent(p, here).collect();
        assert_eq!(all.len(), PER_COMMAND);
        assert_eq!(all[0].source, PER_COMMAND.to_string());
        assert_eq!(all.last().unwrap().source, "1");
        h.clear(p, here);
        h.finish(id, Outcome::Completed);
        assert!(h.recent(p, here).next().is_none());
        assert_eq!(h.recent(p, there).count(), 1);
        h.forget(peer);
        assert!(h.recent(p, there).next().is_none());
    }

    #[test]
    fn the_session_is_bounded_even_with_many_commands() {
        let mut h = History::default();
        for _ in 0..=TOTAL {
            h.start(PastRun::new(
                Uuid::nil(),
                Row::Here(Uuid::new_v4()),
                "You".into(),
            ));
        }
        assert_eq!(h.0.len(), TOTAL);
    }
}
