//! What this computer keeps of proposals, in `proposals.json` in the data
//! home: those paired computers made to it, so one still waiting is there
//! after a restart, and those its programs made, so they can ask about
//! them. A decided one is kept a day, for whoever asks how it went.
//!
//! Losing the file loses no command, only proposals, so a file that can't
//! be read is started anew rather than stopping the app, and an entry a
//! newer version wrote is left out on its own.

use super::{KEEP_DECIDED_MS, Kind, ProposalId, Received, Runs, Sent, SentItem, State, What};
use crate::chain::CommandRef;
use crate::model::{InstanceId, ProjectId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

pub const FILE: &str = "proposals.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Book {
    pub received: Vec<Received>,
    pub sent: Vec<Sent>,
}

/// The file as it is read: every entry on its own.
#[derive(Deserialize)]
struct Loose {
    #[serde(default)]
    received: Vec<Value>,
    #[serde(default)]
    sent: Vec<Value>,
}

impl Book {
    pub fn load(root: &Path) -> Book {
        let path = root.join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Book::default(),
            Err(e) => {
                tracing::warn!(
                    "could not read {}, so starting without proposals: {e}",
                    path.display()
                );
                return Book::default();
            }
        };
        match serde_json::from_slice::<Loose>(&bytes) {
            Ok(loose) => {
                let mut received: Vec<Received> = each(loose.received, "received");
                for r in &mut received {
                    r.finish(r.done_at_ms.unwrap_or(r.at_ms));
                }
                Book {
                    received,
                    sent: each(loose.sent, "sent"),
                }
            }
            Err(e) => {
                tracing::warn!(
                    "{} is not valid, so starting without proposals: {e}",
                    path.display()
                );
                Book::default()
            }
        }
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(&root.join(FILE), &bytes)
    }

    /// Leaves out what no one needs any more: what was decided over a day
    /// ago, and what was to or from a computer no longer paired. Returns
    /// whether it left out anything.
    pub fn forget_old(&mut self, now_ms: i64, paired: &[InstanceId]) -> bool {
        let fresh = |done: Option<i64>| done.is_none_or(|at| now_ms - at < KEEP_DECIDED_MS);
        let before = (self.received.len(), self.sent.len());
        self.received
            .retain(|r| paired.contains(&r.from) && fresh(r.done_at_ms));
        self.sent
            .retain(|s| paired.contains(&s.to) && fresh(s.done_at_ms));
        before != (self.received.len(), self.sent.len())
    }

    pub fn received(&self, from: InstanceId, id: ProposalId) -> Option<&Received> {
        self.received.iter().find(|r| r.from == from && r.id == id)
    }

    pub fn received_mut(&mut self, from: InstanceId, id: ProposalId) -> Option<&mut Received> {
        self.received
            .iter_mut()
            .find(|r| r.from == from && r.id == id)
    }

    /// A project here took the id `now` in place of `old`: what was
    /// proposed for it, or runs a command of it, goes on naming it. One
    /// sent from here names the project of the other computer, whose id is
    /// as it was. Returns whether anything changed.
    pub fn follow_link(&mut self, old: ProjectId, now: ProjectId) -> bool {
        let mut any = false;
        let mut moved = |id: &mut ProjectId| {
            if *id == old {
                *id = now;
                any = true;
            }
        };
        for item in self.received.iter_mut().flat_map(|r| &mut r.items) {
            moved(&mut item.project);
            let steps = match &mut item.what {
                What::NewChain(c) => Some(&mut c.steps),
                What::ChangeChain(c) => c.steps.as_mut(),
                _ => None,
            };
            let Some(steps) = steps else { continue };
            steps.each_mut(|runs| {
                if let Runs::Elsewhere(CommandRef {
                    project: Some(p), ..
                }) = runs
                {
                    moved(p);
                }
            });
        }
        any
    }

    /// The projects that the computer `to` made of what was proposed to it
    /// here, by its ids for them, each with the name that was proposed.
    pub fn made_there(&self, to: InstanceId) -> Vec<(ProjectId, String)> {
        let sent = self.sent.iter().filter(|s| s.to == to);
        let made = |i: &&SentItem| {
            i.kind == Kind::CreateProject && i.state == State::Applied && !i.project.is_nil()
        };
        sent.flat_map(|s| &s.items)
            .filter(made)
            .map(|i| (i.project, i.name.clone()))
            .collect()
    }

    pub fn sent_mut(&mut self, id: ProposalId) -> Option<&mut Sent> {
        self.sent.iter_mut().find(|s| s.id == id)
    }

    /// The proposals still waiting for this computer's user, oldest first.
    pub fn waiting(&self) -> impl Iterator<Item = &Received> {
        self.received.iter().filter(|r| r.waiting())
    }
}

fn each<T: DeserializeOwned>(entries: Vec<Value>, what: &str) -> Vec<T> {
    let read = entries
        .into_iter()
        .filter_map(|v| match serde_json::from_value(v) {
            Ok(entry) => Some(entry),
            Err(e) => {
                tracing::warn!("left out a {what} proposal that could not be read: {e}");
                None
            }
        });
    read.collect()
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
