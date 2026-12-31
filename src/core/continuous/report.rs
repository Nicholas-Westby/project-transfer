//! Tells of a continuous push or pull as it goes on: in its output and its
//! place in the history, in its row and over the window. Only what is new is
//! said, however many passes find the same.

use super::facts::{Facts, What};
use super::state::{OnNow, Ongoing};
use super::words::{self, Bar};
use crate::core::history_tracking::Tracking;
use crate::core::run_limits::Moment;
use crate::core::{CommandRun, OutputLine, StateHandle};
use crate::transfer::continuous::{Part, Passed};
use crate::transfer::projects::now_ms;
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use uuid::Uuid;

mod over;
mod stays;

pub(super) struct Report {
    pub(super) id: Uuid,
    pub(super) what: What,
    ui: StateHandle,
    record: Tracking,
    files: u64,
    passes: u64,
    /// The other computer let it begin.
    on: bool,
    /// Whether any pass came to its end.
    pub(super) began: bool,
    /// What the ones since the last such pass moved, which all broke off with
    /// files on their way.
    pub(super) cut: Option<Part>,
    /// When the last one began that came to its end. Of what changed since
    /// nothing is known to have gone.
    looked: Option<Moment>,
    /// What keeps passes from their end just now.
    pub(super) barred: Option<Bar>,
    /// The last one left out a folder that can be back any moment.
    away: bool,
    /// Its user knows that the other computer has an older version.
    older: bool,
    /// Files that couldn't go, each with the reason that was said.
    stuck: HashMap<String, String>,
    /// Those that the last pass couldn't move, by their paths, with what
    /// they are called.
    failed: HashMap<String, String>,
    /// Files that stay, by folder and path, as they were said.
    left: HashSet<(String, String)>,
    /// Names that one of the disks can't hold, as they were said.
    unheld: HashSet<String>,
    /// Folders that nothing goes of, each with what was said of it.
    left_out: HashSet<(String, String)>,
    slow: bool,
    /// Why the last passes failed, as it was said.
    trouble: Option<String>,
}

impl Report {
    /// The run is under way from here on, and shows as `run`.
    pub(super) fn new(
        id: Uuid,
        what: What,
        ui: StateHandle,
        record: Tracking,
        mut run: CommandRun,
    ) -> Report {
        let on = Ongoing {
            id,
            command: Some(what.command),
            project: what.project,
            peer: what.peer,
            direction: what.direction,
            files: 0,
            passes: 0,
            last: None,
            now: OnNow::Starting,
            left: 0,
            stuck: 0,
            slow: false,
        };
        run.state = Some(on.how());
        ui.update(|s| {
            s.command_runs.insert(what.command, run);
            s.continuous.push(on);
        });
        Report {
            id,
            what,
            ui,
            record,
            files: 0,
            passes: 0,
            on: false,
            began: false,
            cut: None,
            looked: None,
            barred: None,
            away: false,
            older: false,
            stuck: HashMap::new(),
            failed: HashMap::new(),
            left: HashSet::new(),
            unheld: HashSet::new(),
            left_out: HashSet::new(),
            slow: false,
            trouble: None,
        }
    }

    /// It is on from here, and its time counts. False if it was already.
    pub(super) fn begins(&mut self) -> bool {
        self.record.clock().start();
        !std::mem::replace(&mut self.on, true)
    }

    /// A line of its output.
    pub(super) fn line(&self, trouble: bool, text: &str) {
        let text = words::timed(now_ms(), text);
        let line = OutputLine::new(trouble, text.as_str());
        self.ui.update(|s| {
            if let Some(r) = s.command_runs.get_mut(&self.what.command) {
                r.push(line);
            }
        });
        self.record.print(trouble, text);
    }

    fn show(&self, f: impl FnOnce(&mut Ongoing)) {
        // Read first: most often it stands as before, and a window that is
        // drawn again for nothing is what makes one that only waits cost.
        let before = {
            let s = self.ui.lock();
            s.continuous.iter().find(|o| o.id == self.id).cloned()
        };
        let Some(before) = before else { return };
        let mut now = before.clone();
        f(&mut now);
        if now != before {
            let how = now.how();
            self.ui.update(|s| {
                if let Some(o) = s.continuous.iter_mut().find(|o| o.id == self.id) {
                    *o = now;
                }
                if let Some(r) = s.command_runs.get_mut(&self.what.command) {
                    r.state = Some(how);
                }
            });
        }
    }

    pub(super) fn stands(&self, now: OnNow) {
        self.show(|o| o.now = now);
    }

    /// What a pass that came to its end moved, and what it could not.
    pub(super) fn passed(&mut self, f: &Facts, p: &Passed) {
        let began = Moment::now().before(p.took);
        (self.looked, self.barred, self.away) = (Some(began), None, p.away);
        if p.there.is_none() && !std::mem::replace(&mut self.older, true) {
            self.line(false, &words::older(f));
        }
        self.goes_again(p);
        if !p.went.is_empty() {
            self.files += p.went.iter().map(|w| w.files).sum::<u64>();
            self.passes += 1;
            self.line(false, &words::moved(&self.what, f, &p.went));
        }
        self.failed(f, p);
        let left = self.stays(f, p);
        self.unheld(f, p);
        self.left_out(p);
        self.trouble = None;
        // An output that stays empty looks as if it didn't work.
        if !std::mem::replace(&mut self.began, true) && left == 0 && p.quiet() {
            self.line(false, &words::nothing_yet(&self.what, f));
        }
        self.cut = None;
        let (files, passes) = (self.files, self.passes);
        let stuck = self.stuck.len() as u64;
        let moved = !p.went.is_empty();
        self.show(|o| {
            (o.files, o.passes) = (files, passes);
            (o.left, o.stuck) = (left, stuck);
            if moved {
                o.last = Some(Instant::now());
            }
            o.now = match p.away {
                true => OnNow::Away,
                false => OnNow::Waiting,
            };
        });
    }

    /// A pass broke off after `part`.
    pub(super) fn broke(&mut self, part: Part) {
        let all = self.cut.get_or_insert_default();
        all.files += part.files;
        all.removed += part.removed;
    }

    /// Why a pass failed, once while it goes on failing for that.
    pub(super) fn trouble(&mut self, why: &str) {
        self.barred = Some(Bar::Failing);
        if self.trouble.as_deref() != Some(why) {
            self.line(true, &words::unmarked(why));
            self.trouble = Some(why.into());
        }
        self.stands(OnNow::Trouble);
    }

    /// Another computer's transfer writes here, which has been so for a while
    /// if `long`.
    pub(super) fn queues(&mut self, long: bool) {
        self.barred = Some(Bar::Turn);
        if long {
            self.stands(OnNow::Queues);
        }
    }

    pub(super) fn offline(&mut self, f: &Facts) {
        self.barred = Some(Bar::Offline);
        let already = {
            let s = self.ui.lock();
            let mut on = s.continuous.iter();
            on.any(|o| o.id == self.id && o.now == OnNow::Offline)
        };
        if !already {
            self.line(true, &words::offline(f));
            self.stands(OnNow::Offline);
        }
    }

    /// The other computer answers again. Whether anything changed meanwhile
    /// a pass has yet to tell.
    pub(super) fn back(&mut self, f: &Facts) {
        self.barred = Some(Bar::Stopped);
        let was = {
            let s = self.ui.lock();
            let mut on = s.continuous.iter();
            on.any(|o| o.id == self.id && o.now == OnNow::Offline)
        };
        if was {
            self.line(false, &words::back(f));
            self.stands(match self.began {
                true => OnNow::Waiting,
                false => OnNow::Starting,
            });
        }
    }

    /// Whether changes are only noticed by looking every so often. `watches`
    /// says that it is for want of room to watch more folders.
    pub(super) fn slow(&mut self, f: &Facts, slow: bool, watches: bool) {
        if slow && !std::mem::replace(&mut self.slow, true) {
            self.line(true, &words::slow(&self.what, f, watches));
        }
        self.show(|o| o.slow = slow);
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
