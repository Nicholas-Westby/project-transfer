//! One round of checks for changes (`watch`): a connection to the selected
//! computer, then each project in turn, any asked for meanwhile first.

use super::batch::answers;
use super::watch::Checked;
use super::{Core, Stopped, lock};
use crate::model::{InstanceId, ProjectId};
use crate::net::{Connection, Disconnected, lost, on_peer};
use crate::protocol::{ProjectSummary, Request, Response};
use crate::transfer::check::{self, Found, Known};
use crate::transfer::listed::Listing;
use crate::transfer::projects::now_ms;
use anyhow::anyhow;
use std::collections::VecDeque;
use std::iter::once;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;
use tracing::{debug, info};

/// A check that takes longer is given up, so a folder on a drive that
/// stopped answering can't hold up every later check.
const LIMIT: Duration = Duration::from_secs(30 * 60);

const TOO_LONG: &str = "Comparing the two copies took more than 30 minutes, so it stopped. A \
                        folder on either computer may be on a drive that stopped answering.";

/// How long the other computer may take to say what it has. One that hangs
/// would hold up the checks with every other one too.
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

/// A connection for a round, and the other computer's projects.
type Open = (Connection, Vec<ProjectSummary>);

impl Core {
    /// Checks each project of `list` in turn over one connection, any asked
    /// for meanwhile first.
    pub(super) async fn round(&self, peer: InstanceId, list: Vec<ProjectId>, known: &mut Known) {
        let started = Instant::now();
        let name = self.peer_name(peer);
        let mut list = VecDeque::from(list);
        // From the start, as connecting can take a while and Check now
        // should show that it heard.
        self.ui
            .update(|s| s.changes.checking = list.front().copied());
        let (mut checked, mut retried) = (0, None);
        let open = tokio::select! {
            open = self.open_round(peer, &name, &list) => open,
            () = self.watcher.stop.notified() => {
                self.later(list.drain(..));
                None
            }
        };
        if let Some((mut conn, mut theirs)) = open {
            while let Some(p) = self.next(&mut list) {
                let (watching, covered) = self.watching(peer, p);
                if !watching {
                    break;
                }
                if self.busy() {
                    self.later(once(p).chain(list.drain(..)));
                    break;
                }
                if !covered {
                    continue;
                }
                self.ui.update(|s| s.changes.checking = Some(p));
                let looked = check::check_listed(&mut conn, &self.shared, p, &theirs, known);
                let result = tokio::select! {
                    r = tokio::time::timeout(LIMIT, looked) => r,
                    _ = self.watcher.stop.notified() => {
                        self.later(once(p).chain(list.drain(..)));
                        break;
                    }
                };
                checked += 1;
                let (failed, retry) = match result {
                    Ok(Ok(found)) => {
                        self.record(peer, p, Ok(found));
                        continue;
                    }
                    Ok(Err(e)) => {
                        let said = Stopped::of(&e, false).said(&name);
                        if !e.is::<Disconnected>() && answers(&mut conn).await {
                            self.record(peer, p, Err(said));
                            continue;
                        }
                        (said, retried != Some(p))
                    }
                    Err(_) => (TOO_LONG.to_string(), false),
                };
                // The connection is lost or out of step. A new one tells
                // whether the computer went away, which says nothing about
                // the project, or this project broke it, such as with a
                // listing too big to send: it gets one more try, then its
                // error shows.
                match self.open_for_checks(peer, &name).await {
                    Ok(open) => (conn, theirs) = open,
                    Err(e) => {
                        info!("changes: lost the connection to {name}: {failed} {e:#}");
                        break;
                    }
                }
                if retry {
                    retried = Some(p);
                    list.push_front(p);
                } else {
                    self.record(peer, p, Err(failed));
                }
            }
            conn.close().await;
        }
        self.ui.update(|s| s.changes.checking = None);
        let took = started.elapsed().as_secs_f64();
        debug!("changes: checked {checked} projects with {name} in {took:.1} s");
    }

    /// A connection for the round. Unreachable, the status poll says so;
    /// anything else is the same for every project in `list`.
    async fn open_round(
        &self,
        peer: InstanceId,
        name: &str,
        list: &VecDeque<ProjectId>,
    ) -> Option<Open> {
        match self.open_for_checks(peer, name).await {
            Ok(open) => Some(open),
            Err(e) if e.is::<Disconnected>() => {
                debug!("changes: could not reach {name}: {e:#}");
                None
            }
            Err(e) => {
                let why = Stopped::of(&e, false).said(name);
                for p in list {
                    self.record(peer, *p, Err(why.clone()));
                }
                None
            }
        }
    }

    /// Asks again for the `rest` of a round that a transfer or a change of
    /// computer stopped.
    fn later(&self, rest: impl Iterator<Item = ProjectId>) {
        lock(&self.watcher.asks).projects.extend(rest);
    }

    /// The next project to check: one asked for meanwhile, then `list`'s.
    fn next(&self, list: &mut VecDeque<ProjectId>) -> Option<ProjectId> {
        let asked = std::mem::take(&mut lock(&self.watcher.asks).projects);
        for p in asked.into_iter().rev() {
            list.retain(|q| *q != p);
            list.push_front(p);
        }
        list.pop_front()
    }

    /// Whether checks with `peer` still go on, and cover `project`.
    fn watching(&self, peer: InstanceId, project: ProjectId) -> (bool, bool) {
        let s = self.ui.lock();
        let covered = s.me.checks(project) && s.project(project).is_some();
        (s.selected_peer == Some(peer) && s.me.watch.on, covered)
    }

    /// A connection for checks, and the other computer's projects. Its
    /// folders can only be scanned while it lets this one push or pull.
    async fn open_for_checks(&self, peer: InstanceId, name: &str) -> anyhow::Result<Open> {
        let mut conn = self.connect(peer).await.map_err(lost)?;
        let answer = timeout(ANSWERS_WITHIN, conn.request(&Request::Status)).await;
        match answer.map_err(|_| lost(anyhow!("{name} doesn't answer.")))?? {
            Response::Status {
                allows, projects, ..
            } if allows.may_push_to_me || allows.may_pull_from_me => Ok((conn, projects)),
            Response::Status { .. } => Err(on_peer(format!(
                "{name} doesn't allow pushes from or pulls to this computer, which checking \
                 for changes needs. Allow either on {name}."
            ))),
            Response::Refused { reason } => Err(on_peer(reason)),
            _ => Err(on_peer(format!(
                "{name} answered the status request in a way this version doesn't know. Update \
                 Project Transfer on both computers."
            ))),
        }
    }

    /// Shows what a check of `project` found, unless the window moved on to
    /// another computer, or checks no longer cover it.
    fn record(
        &self,
        peer: InstanceId,
        project: ProjectId,
        found: Result<(Found, Listing), String>,
    ) {
        let files_alone = self.ui.lock().takes_files_alone(peer, project);
        let (found, list) = match found {
            Ok((found, list)) if files_alone => (Ok(found.of_files_alone(&list)), list),
            Ok((found, list)) => (Ok(found), list),
            Err(why) => (Err(why), Listing::default()),
        };
        let now = Checked {
            at_ms: now_ms(),
            found,
            list: Arc::new(list),
        };
        let said = now.found.clone();
        let (before, project_name) = self.ui.update(|s| {
            let shown = s.selected_peer == Some(peer) && s.me.checks(project);
            let name = s
                .project(project)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            let before = shown.then(|| s.changes.checked.insert(project, now).map(|c| c.found));
            (before, name)
        });
        // Only what changed, so the log says when a project fell behind
        // without a line every few minutes.
        if !before.is_some_and(|b| b.as_ref() != Some(&said)) {
            return;
        }
        let peer = self.peer_name(peer);
        match said {
            Ok(found) => info!("changes: {project_name} compared with {peer}: {found:?}"),
            Err(why) => info!("changes: could not compare {project_name} with {peer}: {why}"),
        }
    }
}
