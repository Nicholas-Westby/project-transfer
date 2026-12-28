//! Checks for changes: the starred projects compared with the selected
//! computer every so often, when the window comes forward, when that
//! computer comes online and after a transfer, so the window can show which
//! have changes waiting on either side. One task makes every check, a
//! project at a time over one connection per round, and a transfer goes
//! first. When to check is `watch_plan`'s; a round is `watch_round`'s.

use super::watch_plan::{Now, Plan, Round, decide};
use super::{AppCore, Core, UiState, lock};
use crate::model::{InstanceId, ProjectId};
use crate::transfer::check::{Found, Known, Newer, Side};
use crate::transfer::listed::Listing;
use crate::transfer::projects::now_ms;
use crate::transfer::seen::Seen;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// The longest the loop sleeps between looks. Timers stop while the
/// computer sleeps, so waking up is noticed by the wall clock at the next
/// look.
const TICK: Duration = Duration::from_secs(60);

/// What the checks found, for the selected computer only: choosing another
/// one clears it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub checked: HashMap<ProjectId, Checked>,
    /// The project being compared right now.
    pub checking: Option<ProjectId>,
    /// When the next round of every starred project is due, by the wall
    /// clock.
    pub next_ms: Option<i64>,
}

/// The latest check of one project.
#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    /// When it finished.
    pub at_ms: i64,
    /// What it found, or why it couldn't compare the two copies.
    pub found: Result<Found, String>,
    /// The files it counted. Shared, as the window copies it every frame.
    pub list: Arc<Listing>,
}

/// How many files changed on this computer alone, on the other alone and
/// on both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub here: u64,
    pub there: u64,
    pub both: u64,
}

impl Checked {
    /// What it counted; None where the two copies couldn't be compared.
    pub fn counts(&self) -> Option<Counts> {
        let (here, there) = match self.found.as_ref().ok()? {
            Found::Same => (0, 0),
            Found::Newer(n) => (n.here, n.there),
            Found::NotThere { files } => (*files, 0),
        };
        Some(Counts {
            here: here.saturating_sub(self.list.counted_twice(Side::Here)),
            there: there.saturating_sub(self.list.counted_twice(Side::There)),
            both: self.list.both.len() as u64,
        })
    }
}

impl Changes {
    /// Takes what just went from `project`'s list off it, so that the
    /// window doesn't offer it again until the next check has looked.
    pub(super) fn went(&mut self, project: ProjectId, seen: &Seen) {
        let Some(c) = self.checked.get_mut(&project) else {
            return;
        };
        let Ok(Found::Newer(n)) = &mut c.found else {
            return;
        };
        let (here, there) = Arc::make_mut(&mut c.list).take_off(&seen.files);
        n.here = n.here.saturating_sub(here);
        n.there = n.there.saturating_sub(there);
        n.description = n.description.filter(|_| !seen.description);
        if *n == Newer::default() && c.list.is_empty() {
            c.found = Ok(Found::Same);
        }
    }
}

/// What the rest of the app asks of the checks.
#[derive(Default)]
pub(super) struct Watcher {
    wake: Notify,
    /// Stops the check under way: another computer was chosen, checks
    /// were turned off or a transfer is starting.
    pub(super) stop: Notify,
    pub(super) asks: Mutex<Asks>,
    focused: AtomicBool,
    showing: Mutex<Option<ProjectId>>,
}

/// The project that comes to show is checked again after this long.
const FRESH_MS: i64 = 30_000;

#[derive(Debug, Default)]
pub(super) struct Asks {
    /// Projects to check before the rest, the latest asked first.
    pub(super) projects: Vec<ProjectId>,
    /// Every starred project, now.
    pub(super) all: bool,
    /// Every starred project, unless the last round is fresh.
    pub(super) fresh: bool,
}

impl Watcher {
    fn ask(&self, f: impl FnOnce(&mut Asks)) {
        f(&mut lock(&self.asks));
        self.wake.notify_one();
    }
}

impl AppCore {
    /// Whether the window has the focus, told every frame. Coming forward
    /// checks again, unless the last check is fresh.
    pub fn focused(&self, focused: bool) {
        let w = &self.core.watcher;
        if w.focused.swap(focused, Ordering::Relaxed) != focused && focused {
            w.ask(|a| a.fresh = true);
        }
    }

    /// Which project the window shows, told every frame. One that comes to
    /// show is checked again, unless its last check is fresh: its list of
    /// files is what its user goes by.
    pub fn showing(&self, project: Option<ProjectId>) {
        let before = std::mem::replace(&mut *lock(&self.core.watcher.showing), project);
        let Some(id) = project.filter(|_| project != before) else {
            return;
        };
        let old = {
            let s = self.core.ui.lock();
            let at = s.changes.checked.get(&id).map(|c| c.at_ms);
            s.me.checks(id) && at.is_none_or(|at| now_ms().saturating_sub(at) > FRESH_MS)
        };
        if old {
            self.core.check_soon(id);
        }
    }
}

impl Core {
    /// Checks those that checks cover now and that have no result yet.
    pub(super) fn check_new_ones(&self) {
        let new: Vec<ProjectId> = {
            let s = self.ui.lock();
            let ids = s.projects.iter().map(|p| p.id);
            ids.filter(|id| s.me.checks(*id) && !s.changes.checked.contains_key(id))
                .collect()
        };
        for id in new.into_iter().rev() {
            self.check_soon(id);
        }
    }

    /// Forgets what was found in projects that checks no longer cover and
    /// that no group keeps for later.
    pub(super) fn forget_uncovered(&self) {
        self.ui.update(|s| {
            let me = &s.me;
            let kept = |id: &ProjectId| {
                me.checks(*id)
                    || (me.watch.on && me.watch.shown_group && !me.project_groups.lists(*id))
            };
            s.changes.checked.retain(|id, _| kept(id));
        });
    }

    /// Checks `project` before the rest, if checks cover it.
    pub(super) fn check_soon(&self, project: ProjectId) {
        self.watcher.ask(|a| {
            a.projects.retain(|p| *p != project);
            a.projects.insert(0, project);
        });
    }

    /// Checks every starred project now.
    pub(super) fn check_all(&self) {
        self.watcher.ask(|a| a.all = true);
    }

    /// Checks every starred project, unless the last round is fresh.
    pub(super) fn check_if_stale(&self) {
        self.watcher.ask(|a| a.fresh = true);
    }

    /// Works out again when the next round is due, as the settings changed.
    pub(super) fn reschedule(&self) {
        self.watcher.wake.notify_one();
    }

    /// Stops the check under way; what it hadn't checked is asked again.
    pub(super) fn stop_checks(&self) {
        self.watcher.stop.notify_waiters();
    }

    pub(super) async fn watch_loop(self) {
        let mut r = Round::default();
        // What hashing found holds for one computer's copies only. Kept for
        // each, so going back to one doesn't hash it all again.
        let mut known: HashMap<InstanceId, Known> = HashMap::new();
        loop {
            let now = self.now();
            let plan = decide(&now, &mut lock(&self.watcher.asks), &mut r);
            match plan {
                Plan::Wait(None) => {
                    self.show_next(&now, None);
                    self.watcher.wake.notified().await;
                }
                // Held up by a transfer or an offline computer: the time
                // shown stands, and the window stops showing it once past.
                Plan::Wait(Some(wait)) => self.nap(wait).await,
                Plan::Due(wait) => {
                    let wait_ms = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
                    self.show_next(&now, Some(now.at_ms.saturating_add(wait_ms)));
                    self.nap(wait).await;
                }
                Plan::Check { peer, list, all } => {
                    let started = Instant::now();
                    if all {
                        r.started(now.at_ms);
                        // The projects this round hasn't reached yet are
                        // checked now, so no time shows until it ends.
                        self.show_next(&now, None);
                    }
                    self.round(peer, list, known.entry(peer).or_default()).await;
                    if all {
                        r.finished(started.elapsed());
                    }
                }
            }
        }
    }

    /// Waits `wait`, or until asked. A look at least every `TICK` notices
    /// a night asleep.
    async fn nap(&self, wait: Duration) {
        tokio::select! {
            _ = tokio::time::sleep(wait.min(TICK)) => {}
            _ = self.watcher.wake.notified() => {}
        }
    }

    /// Tells the window when the next round is due, unless it moved on to
    /// another computer or checks were turned off since `now` was read.
    fn show_next(&self, now: &Now, next_ms: Option<i64>) {
        let shown = |s: &UiState| next_ms.filter(|_| s.selected_peer == now.peer && s.me.watch.on);
        // Every look while waiting works the same time out again, which
        // needs no repaint.
        let same = {
            let s = self.ui.lock();
            s.changes.next_ms == shown(&s)
        };
        if !same {
            self.ui.update(|s| s.changes.next_ms = shown(s));
        }
    }

    /// What the loop needs to know of the app, read at once.
    fn now(&self) -> Now {
        let s = self.ui.lock();
        let w = &s.me.watch;
        let online = s.selected_peer.and_then(|id| s.peer(id));
        let here = s.projects.iter().map(|p| p.id);
        Now {
            on: w.on,
            every: every(w.every_min),
            peer: s.selected_peer,
            online: online.is_some_and(|p| p.online),
            busy: s.transfer.busy(),
            covered: here.filter(|id| s.me.checks(*id)).collect(),
            at_ms: now_ms(),
        }
    }
}

/// `minutes`, kept to between one minute and a day.
pub fn every(minutes: u32) -> Duration {
    Duration::from_secs(60 * u64::from(minutes.clamp(1, 24 * 60)))
}

/// "every 15 minutes" or "every hour", as a sentence says it.
pub fn how_often(minutes: u32) -> String {
    match minutes.clamp(1, 24 * 60) {
        1 => "every minute".into(),
        60 => "every hour".into(),
        m if m % 60 == 0 => format!("every {} hours", m / 60),
        m => format!("every {m} minutes"),
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
