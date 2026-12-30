//! A run on another computer that a program on this one asked for, as the
//! window shows it while it goes on.

use super::remote_calls::{Key, RemoteAsk};
use super::state::{CommandRun, RunStatus};
use super::{Core, RunClock, lock};
use crate::net::{Connection, RunEnd, RunEvent};
use tokio_util::sync::CancellationToken;

/// A program may queue several runs of a command. Only take its row once
/// the host actually starts this run. Never replace a manual run's Stop.
struct ProgramPanel<'a> {
    core: &'a Core,
    key: Key,
    status: RunStatus,
    clock: RunClock,
}

impl<'a> ProgramPanel<'a> {
    fn start(core: &'a Core, key: Key, stop: CancellationToken, clock: &RunClock) -> Option<Self> {
        {
            let mut visible = lock(&core.remote_calls.visible);
            let std::collections::hash_map::Entry::Vacant(place) = visible.entry(key) else {
                return None;
            };
            place.insert(stop);
        }
        core.ui.update(|s| {
            if s.peer(key.0).is_some() {
                let run = CommandRun {
                    clock: clock.clone(),
                    by_program: true,
                    ..CommandRun::started(None)
                };
                s.remote_runs.insert(key, run);
            }
        });
        Some(Self {
            core,
            key,
            status: RunStatus::Exited(None),
            clock: clock.clone(),
        })
    }

    fn event(&self, event: RunEvent) {
        self.core.ui.update(|s| {
            if let Some(run) = s.remote_runs.get_mut(&self.key) {
                run.told(event);
            }
        });
    }
}

// A timeout or a program going away drops the future along with the
// connection. Make sure its row never remains stuck on Running.
impl Drop for ProgramPanel<'_> {
    fn drop(&mut self) {
        self.clock.end(None);
        self.core.ui.update(|s| {
            if let Some(run) = s.remote_runs.get_mut(&self.key) {
                run.status = self.status.clone();
            }
        });
        lock(&self.core.remote_calls.visible).remove(&self.key);
    }
}

impl Core {
    /// `follow_remote` for a program: `clock` counts the run, for the
    /// window as for the program's answer.
    pub(super) async fn follow_program(
        &self,
        conn: Connection,
        ask: &RemoteAsk,
        clock: &RunClock,
        mut tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<Option<i32>> {
        let stop = CancellationToken::new();
        let mut panel = None;
        let report = |event: RunEvent| {
            clock.told(&event);
            // Once: said again, it would find this run's own place taken,
            // and dropping the panel would end its row and its Stop.
            if event == RunEvent::Started && panel.is_none() {
                let key = ask.key();
                panel = ProgramPanel::start(self, key, stop.clone(), clock);
            } else if let Some(p) = &panel {
                p.event(event.clone());
            }
            tell(event);
        };
        let result = tokio::select! {
            result = self.follow_remote(conn, ask, report) => result,
            _ = stop.cancelled() => Ok(RunEnd::default()),
        };
        clock.end(result.as_ref().ok().and_then(|end| end.took));
        let result = result.map(|end| end.code);
        if let Some(mut p) = panel {
            p.status = match &result {
                Ok(code) => RunStatus::Exited(*code),
                Err(e) => RunStatus::Failed(format!("{e:#}")),
            };
        }
        result
    }
}
