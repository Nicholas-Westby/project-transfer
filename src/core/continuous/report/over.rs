//! What is told once a continuous push or pull is over: in its output, in
//! its row and in Activity.

use super::super::facts::Facts;
use super::super::words::{self, Bar, Came, End, Never};
use super::Report;
use crate::core::run_limits::Moment;
use crate::core::{HowOn, Outcome, RunStatus};
use crate::transfer::projects::now_ms;

impl Report {
    /// It is over: says so wherever it showed, and in Activity. `waits` says
    /// why something may have changed that no pass took, where that is so.
    pub(in crate::core::continuous) fn ended(self, f: &Facts, end: &End, waits: Option<Bar>) {
        let cannot = match end {
            End::Cannot(why) => Some(why.clone()),
            _ => None,
        };
        // Why it can't go on says enough.
        let never = |why| Never {
            whole: self.looked.map(|at| Moment::now().since(at)),
            but_some: self.cut.is_some(),
            why,
        };
        let came = Came {
            files: self.files,
            passes: self.passes,
            cut: self.cut.map(|p| p.files + p.removed),
            stuck: self.failed.len() as u64,
            waits: waits.filter(|_| cannot.is_none()).map(never),
            left_out: self.away,
        };
        if let Some(after) = came.cut {
            self.line(true, &words::cut_short(&self.what, after));
        }
        if !self.failed.is_empty() {
            let mut all: Vec<&str> = self.failed.values().map(|s| &**s).collect();
            all.sort();
            self.line(true, &words::never_went(&self.what, &all));
        }
        if let Some(n) = came.waits {
            self.line(true, &words::waited(&self.what, f, n));
        }
        let last = match &cannot {
            Some(why) if !self.on => words::not_started(why),
            _ => end.line(f),
        };
        self.line(cannot.is_some(), &words::unmarked(&last));
        // The time stands still with it. One that was never on has none.
        let clock = self.record.clock().clone();
        clock.end(None);
        let status = match &cannot {
            Some(why) => RunStatus::Failed(words::unmarked(why)),
            None => RunStatus::Exited(None),
        };
        let short = cannot.is_none() && came.short();
        let state = match &cannot {
            // The reason is the status, and says more than the time.
            Some(_) if !self.began => None,
            _ => Some(HowOn {
                words: match short {
                    true => words::short(&self.what, now_ms()),
                    false => end.state(f, now_ms()),
                },
                look: cannot.is_some() || short,
            }),
        };
        let (id, command) = (self.id, self.what.command);
        self.ui.update(|s| {
            s.continuous.retain(|o| o.id != id);
            if let Some(r) = s.command_runs.get_mut(&command) {
                (r.status, r.state) = (status, state);
            }
        });
        let said = match &cannot {
            Some(why) if !self.began => words::never_began(&self.what, f, why),
            _ => words::ended(&self.what, f, end, came),
        };
        match cannot.is_some() {
            true => self.ui.error(said),
            false if came.needs_a_look() => self.ui.warn(said),
            false => self.ui.info(said),
        }
        self.record.finish(match cannot {
            Some(_) => Outcome::Failed,
            None => Outcome::Stopped,
        });
    }
}
