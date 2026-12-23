//! A small replay window per paired computer. Each computer has its own
//! opaque cursor so activity in other projects is invisible to it.
use super::Shared;
use crate::core::RunStatus;
use crate::model::{Command, CommandId, InstanceId, Peer, ProjectId};
use crate::protocol::Response;
use crate::remote_commands::to_run;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio::time::{Duration, Instant, timeout_at};
use uuid::Uuid;

const CAPACITY: usize = 128;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Completion {
    pub id: Uuid,
    pub command_id: CommandId,
    pub project_id: ProjectId,
    pub exit_code: Option<i32>,
    pub stopped: bool,
    pub at_ms: i64,
    /// How long it ran. None from a version that didn't time runs, and
    /// for a run that never got as far as starting.
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

struct History {
    before: Uuid,
    events: VecDeque<Completion>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            before: Uuid::new_v4(),
            events: Default::default(),
        }
    }
}

impl History {
    fn cursor(&self) -> Uuid {
        self.events.back().map_or(self.before, |e| e.id)
    }

    fn push(&mut self, mut event: Completion) {
        event.id = Uuid::new_v4();
        if self.events.len() == CAPACITY {
            self.before = self.events.pop_front().unwrap().id;
        }
        self.events.push_back(event);
    }

    fn since(&self, after: Uuid) -> Option<Vec<Completion>> {
        let start = if self.before == after {
            0
        } else {
            self.events.iter().position(|e| e.id == after)? + 1
        };
        Some(self.events.iter().skip(start).cloned().collect())
    }
}

#[derive(Clone, Default)]
pub struct RunEvents {
    histories: Arc<Mutex<HashMap<InstanceId, History>>>,
    changed: Arc<Notify>,
}

impl RunEvents {
    pub(crate) fn forget(&self, peer: InstanceId) {
        self.histories.lock().unwrap().remove(&peer);
        self.changed.notify_waiters();
    }

    /// Capture the audience at start. A later grant cannot reveal earlier
    /// runs. What this gives back takes how the run ended, and after how
    /// long.
    pub(crate) fn started(
        &self,
        project: ProjectId,
        command: &Command,
    ) -> impl FnOnce(&RunStatus, Option<Duration>) + use<> {
        let listeners = command
            .remote
            .as_ref()
            .map(|r| r.computers.clone())
            .unwrap_or_default();
        let cmd = command.id;
        let log = self.clone();
        move |status, took| {
            if listeners.is_empty() {
                return;
            }
            let event = Completion {
                id: Uuid::nil(),
                command_id: cmd,
                project_id: project,
                exit_code: match status {
                    RunStatus::Exited(code) => *code,
                    _ => None,
                },
                stopped: matches!(status, RunStatus::Exited(None)),
                at_ms: crate::transfer::projects::now_ms(),
                duration_ms: took.map(crate::units::millis),
            };
            let mut histories = log.histories.lock().unwrap();
            for id in listeners {
                histories.entry(id).or_default().push(event.clone());
            }
            log.changed.notify_waiters();
        }
    }

    pub(super) async fn read(
        &self,
        shared: &Shared,
        peer: &Peer,
        after: Option<Uuid>,
        wait: u32,
    ) -> Response {
        let until = Instant::now() + Duration::from_secs(wait.min(25).into());
        let mut expired = false;
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let peers = shared.peers.read().await;
                if !peers
                    .iter()
                    .any(|p| p.id == peer.id && p.fingerprint == peer.fingerprint)
                {
                    return Response::Refused {
                        reason: "This computer is no longer paired.".into(),
                    };
                }
                let projects = shared.projects.read().await;
                let mut histories = self.histories.lock().unwrap();
                let history = histories.entry(peer.id).or_default();
                let cursor = history.cursor();
                let mut events = history.since(after.unwrap_or(cursor));
                let missed = events.is_none();
                let events = events.get_or_insert_default();
                events.retain(|e| to_run(&projects, e.project_id, e.command_id, peer.id).is_some());
                if after.is_none() || !events.is_empty() || expired || missed || wait == 0 {
                    return Response::RunEvents {
                        cursor,
                        missed,
                        events: std::mem::take(events),
                    };
                }
            }
            expired = timeout_at(until, changed).await.is_err();
        }
    }
}
