//! The continuous pushes and pulls that other computers have on with this
//! one (`net::continuous`): they show over the window here too, where its
//! user can stop them, and all that one brings is one entry in the inbox.

use super::state::{OnNow, Ongoing};
use super::words;
use crate::core::{Core, lock};
use crate::model::{Direction, InstanceId, ProjectId};
use crate::net::{Brought, OnHere, Over, PassHere, Paths};
use crate::transfer::projects::now_ms;
use crate::transfer::seen::Seen;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// How far apart the checks for changes are that follow their passes: each
/// reads all of the project's files on both computers.
const APART: Duration = Duration::from_secs(60);
/// How long after the last pass one is made. In the middle of someone's work
/// it would find what the next pass brings.
const AFTER: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(super) struct Others {
    /// Those that had an entry in the inbox. One that its user took off
    /// stays off.
    listed: HashSet<Uuid>,
    checks: HashMap<ProjectId, Check>,
}

/// The checks of one project that follow passes.
#[derive(Default)]
struct Check {
    /// When the last one was made.
    made: Option<Instant>,
    /// When the next one is due, where one is.
    due: Option<Instant>,
}

impl Core {
    pub(in crate::core) fn others_began(&self, what: OnHere) {
        let on = Ongoing {
            id: what.id,
            command: None,
            project: what.project,
            peer: what.peer,
            direction: what.direction,
            files: 0,
            passes: 0,
            last: None,
            now: OnNow::Waiting,
            left: 0,
            stuck: 0,
            slow: false,
        };
        let (peer, name) = (self.peer_name(what.peer), self.named_project(what.project));
        self.ui.update(|s| s.continuous.push(on));
        self.ui.info(match what.direction {
            Direction::Push => format!("{peer} is pushing `{name}` here as it changes."),
            Direction::Pull => format!("{peer} is pulling `{name}` from here as it changes."),
        });
    }

    /// `rest` is what a pass brought that was cut short.
    pub(in crate::core) fn others_ended(&self, what: OnHere, how: Over, rest: Brought) {
        let Brought { files, removed, .. } = rest;
        if let Some(peer) = self.count_pass(what.id, files + removed) {
            let counts = [files, removed, 0, 0];
            self.arrived_by(what.id, what.project, peer, counts, false);
            self.in_line(peer, what.project, files + removed, &rest.paths);
        }
        let on = self.ui.update(|s| {
            let at = s.continuous.iter().position(|o| o.id == what.id)?;
            Some(s.continuous.remove(at))
        });
        lock(&self.continuous.theirs).listed.remove(&what.id);
        let Some(on) = on else { return };
        let (peer, name) = (self.peer_name(what.peer), self.named_project(what.project));
        self.ui.info(words::theirs_ended(&peer, &name, &on, how));
        if on.passes > 0 {
            self.check_soon(what.project);
        }
    }

    /// A pass of one brought files here.
    pub(in crate::core) async fn pass_arrived(&self, p: PassHere, project: ProjectId, n: [u64; 4]) {
        // Its last transfer shows.
        self.sync_projects().await;
        let [files, removed, _, failed] = n;
        let peer = self.count_pass(p.id, files + removed);
        if let Some(peer) = peer {
            self.arrived_by(p.id, project, peer, n, false);
            self.in_line(peer, project, files + removed, &p.paths);
        }
        if failed > 0 {
            tracing::debug!("{failed} files of a continuous push could not be written");
        }
        if files + removed > 0 {
            self.check_after(project);
        }
    }

    /// A pass of one took `files` from here.
    pub(in crate::core) fn pass_left(&self, p: PassHere, project: ProjectId, files: u64) {
        if let Some(peer) = self.count_pass(p.id, files) {
            self.in_line(peer, project, files, &p.paths);
        }
        if files > 0 {
            self.check_after(project);
        }
    }

    /// Takes what a pass moved off the list on the project's page, which a
    /// check made before it. One whose file can't be written is made again
    /// and again and moves nothing: no check is given up or put off for it.
    fn in_line(&self, peer: InstanceId, project: ProjectId, moved: u64, paths: &Paths) {
        if moved == 0 {
            return;
        }
        self.continuous.passed((project, peer));
        self.ui.update(|s| {
            if s.selected_peer != Some(peer) {
                return;
            }
            let list = s.changes.checked.get(&project).map(|c| c.list.clone());
            let files = list.map(|l| l.among(&paths.0)).unwrap_or_default();
            let seen = Seen {
                files,
                ..Default::default()
            };
            s.changes.went(project, &seen);
        });
    }

    /// Counts a pass of the one with `id`, and says whose that is.
    fn count_pass(&self, id: Uuid, files: u64) -> Option<InstanceId> {
        self.ui.update(|s| {
            let on = s.continuous.iter_mut().find(|o| o.id == id)?;
            if files > 0 {
                on.files = on.files.saturating_add(files);
                on.passes += 1;
                on.last = Some(Instant::now());
            }
            Some(on.peer)
        })
    }

    /// Has the lists on the project's page looked at again, once no pass has
    /// come for a moment and no more than once a minute.
    fn check_after(&self, project: ProjectId) {
        let waits = lock(&self.continuous.theirs)
            .checks
            .entry(project)
            .or_default()
            .after(Instant::now());
        if waits {
            return;
        }
        let core = self.clone();
        tokio::spawn(async move {
            // Another pass puts it off.
            while let Some(at) = core.check_waits(project) {
                tokio::time::sleep_until(at.into()).await;
            }
            core.check_soon(project);
        });
    }

    /// Until when the check that is due waits. It counts as made once that
    /// is None.
    fn check_waits(&self, project: ProjectId) -> Option<Instant> {
        let mut noted = lock(&self.continuous.theirs);
        noted.checks.get_mut(&project)?.waits(Instant::now())
    }

    /// Notes in the inbox what a pass brought, in the one entry that the
    /// continuous push or pull `id` has there.
    pub(super) fn arrived_by(
        &self,
        id: Uuid,
        project: ProjectId,
        peer: InstanceId,
        counts: [u64; 4],
        asked: bool,
    ) {
        let [files, removed, kept, failed] = counts;
        if files + removed + failed == 0 {
            return;
        }
        let new = lock(&self.continuous.theirs).listed.insert(id);
        let known = self.ui.update(|s| {
            let Some(at) = s.arrivals.iter().position(|a| a.id == id) else {
                return false;
            };
            let mut entry = s.arrivals.remove(at);
            entry.at_ms = now_ms();
            entry.files += files;
            entry.removed += removed;
            entry.kept += kept;
            // The same file can fail in one pass after the other.
            entry.failed = failed;
            s.arrivals.insert(0, entry);
            true
        });
        if !known && new {
            self.arrived_as(id, project, peer, counts, asked);
        }
    }

    /// This computer's user wants no more of another one's.
    pub(in crate::core) fn stop_theirs(&self, id: Uuid) {
        self.shared.continuous.stop(id, &self.shared.events);
    }

    pub(super) fn named_project(&self, id: ProjectId) -> String {
        let s = self.ui.lock();
        s.project(id).map_or("a project".into(), |p| p.name.clone())
    }
}

impl Check {
    /// A pass came. Returns whether a check waited already.
    fn after(&mut self, now: Instant) -> bool {
        let at = self.made.map(|made| made + APART);
        let at = at.unwrap_or(now).max(now + AFTER);
        self.due.replace(at).is_some()
    }

    fn waits(&mut self, now: Instant) -> Option<Instant> {
        let due = self.due.filter(|at| *at > now);
        if due.is_none() {
            (self.made, self.due) = (Some(now), None);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Someone types for a while, and stops.
    #[test]
    fn a_check_waits_until_passes_pause_and_none_is_a_minute_from_the_last() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let mut c = Check::default();
        assert!(!c.after(t), "the first one asks for it");
        assert_eq!(c.waits(t), Some(at(3)));
        assert!(c.after(at(2)), "the next only puts it off");
        assert_eq!(c.waits(at(3)), Some(at(5)));
        assert_eq!(c.waits(at(5)), None);
        // The next one after that has to wait longer.
        assert!(!c.after(at(6)));
        assert_eq!(c.waits(at(9)), Some(at(65)));
        assert!(c.after(at(64)));
        assert_eq!(c.waits(at(65)), Some(at(67)));
        assert_eq!(c.waits(at(68)), None);
        assert!(!c.after(at(500)));
        assert_eq!(c.waits(at(500)), Some(at(503)));
    }
}
