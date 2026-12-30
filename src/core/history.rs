//! Recent runs are private to this window. Keep parameters and output out
//! of Debug, the log, backups and the wire, and share them across frame
//! snapshots.
use super::run_output::{RunOutput, TOTAL};
use super::{OutputLine, RunClock, RunStatus};
use super::{chain_run::ChainRun, remote_calls::RemoteAsk};
use crate::model::{CommandId, InstanceId, ProjectId, groups::Row};
use crate::run_files::RunFolder;
use crate::transfer::projects::now_ms;
use std::collections::VecDeque;
use std::sync::Arc;
use uuid::Uuid;

const PER_COMMAND: usize = 50;
const RUNS: usize = 512;
const BYTES: usize = 64 * 1024;

#[derive(Clone, Default)]
pub struct History {
    /// Newest first.
    runs: Arc<VecDeque<Arc<PastRun>>>,
    /// What the output of all of them takes.
    printed: usize,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("count", &self.runs.len())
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
    pub output: RunOutput,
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
            output: RunOutput::default(),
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
        // Even an input with no files gets a temporary folder path.
        let file_inputs = folder.map(RunFolder::inputs).unwrap_or_default();
        for (k, v) in inputs {
            if !file_inputs.iter().any(|f| f.var == *k) {
                run.parameter(k, v);
            }
        }
        for file in folder.into_iter().flat_map(RunFolder::files) {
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
        run.id = c.entry;
        for ((n, step), args) in c.steps.numbered().into_iter().zip(&c.args) {
            let inputs = crate::command_inputs::inputs(&step.command.command.line);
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
}

impl History {
    pub fn recent(&self, project: ProjectId, row: Row) -> impl Iterator<Item = &PastRun> {
        self.runs
            .iter()
            .map(Arc::as_ref)
            .filter(move |r| (r.project, r.row) == (project, row))
    }

    pub fn start(&mut self, run: PastRun) {
        let all = Arc::make_mut(&mut self.runs);
        let of = (run.project, run.row);
        // One by another computer is told of only once it is over.
        let later = all.iter().take_while(|r| r.at_ms > run.at_ms).count();
        all.insert(later, Arc::new(run));
        drop_oldest(all, PER_COMMAND, |r| (r.project, r.row) == of);
        drop_oldest(all, RUNS, |_| true);
        self.count();
    }

    pub fn finish(&mut self, id: Uuid, outcome: Outcome) {
        let mut runs = Arc::make_mut(&mut self.runs).iter_mut();
        if let Some(run) = runs.find(|r| r.id == id) {
            Arc::make_mut(run).outcome = outcome;
        }
    }

    /// Keeps what the run `id` printed, as `RunOutput::print` does, unless
    /// it was cleared. The oldest runs make room for it, those still going
    /// last: they may have more to say, and have for hours.
    pub fn print(&mut self, id: Uuid, line: &Arc<OutputLine>, continued: bool) {
        let runs = Arc::make_mut(&mut self.runs);
        let Some(run) = runs.iter_mut().find(|r| r.id == id) else {
            return;
        };
        let output = &mut Arc::make_mut(run).output;
        self.printed -= output.bytes();
        output.print(line, continued);
        self.printed += output.bytes();
        while self.printed > TOTAL {
            let kept = |r: &Arc<PastRun>| !r.output.is_empty();
            let over = |r: &Arc<PastRun>| kept(r) && r.outcome != Outcome::Running;
            let oldest = runs.iter().rposition(over);
            let Some(oldest) = oldest.or_else(|| runs.iter().rposition(kept)) else {
                break;
            };
            let output = &mut Arc::make_mut(&mut runs[oldest]).output;
            self.printed -= output.bytes();
            output.empty();
        }
    }

    /// Runs left the list, and their output with them.
    fn count(&mut self) {
        self.printed = self.runs.iter().map(|r| r.output.bytes()).sum();
    }

    pub(super) fn clear(&mut self, project: ProjectId, row: Row) {
        Arc::make_mut(&mut self.runs).retain(|r| (r.project, r.row) != (project, row));
        self.count();
    }

    /// The local project can take on its peer's ID upon the first transfer.
    pub(super) fn follow_link(&mut self, old: ProjectId, now: ProjectId) {
        for run in Arc::make_mut(&mut self.runs) {
            if run.project == old && matches!(run.row, Row::Here(_)) {
                Arc::make_mut(run).project = now;
            }
        }
    }

    pub(super) fn forget(&mut self, peer: InstanceId) {
        Arc::make_mut(&mut self.runs).retain(|r| !matches!(r.row, Row::There(id,_) if id==peer));
        self.count();
    }
}

/// Leaves `most` of the runs that are `among` them: the oldest go, those
/// that still go on last. What such a run prints and how it ends would
/// have no place any more.
fn drop_oldest(all: &mut VecDeque<Arc<PastRun>>, most: usize, among: impl Fn(&PastRun) -> bool) {
    let extra = all.iter().filter(|r| among(r)).count().saturating_sub(most);
    for _ in 0..extra {
        let over = |r: &Arc<PastRun>| among(r) && r.outcome != Outcome::Running;
        let oldest = all.iter().rposition(over);
        if let Some(oldest) = oldest.or_else(|| all.iter().rposition(|r| among(r))) {
            all.remove(oldest);
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
