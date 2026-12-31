//! The files here that a push goes by: watched, and what comes of a change.

use super::Session;
use crate::core::run_limits::Moment;
use crate::file_watch::{FileWatch, Place, Slow, State};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::watch;

/// The first word of a watch, here and there, is that it began. Until then
/// nobody told of anything.
const BEGAN: u64 = 1;

pub(super) struct Files {
    places: Vec<PathBuf>,
    rules: IgnoreSpec,
    heard: watch::Receiver<State>,
    /// What was heard last.
    last: State,
    _watch: FileWatch,
}

impl Files {
    /// Whether it watches these by these rules.
    pub(super) fn are(&self, places: &[PathBuf], rules: &IgnoreSpec) -> bool {
        self.places == places && self.rules == *rules
    }

    /// When one of them changed last, also if nobody was woken for it.
    pub(super) fn latest(&self) -> Option<Instant> {
        self.heard.borrow().latest
    }
}

impl Session {
    pub(super) fn watching(&self, places: &[PathBuf], rules: &IgnoreSpec) -> Result<Files, String> {
        let matcher = Matcher::new(rules);
        let matcher = matcher.map_err(|e| format!("The ignore list is not valid: {e:#}"))?;
        let place = |root: &PathBuf| Place {
            root: root.clone(),
            rules: matcher.clone(),
        };
        let all = places.iter().map(place).collect();
        let watch = FileWatch::start(all, self.core.continuous.pace.files());
        Ok(Files {
            places: places.to_vec(),
            rules: rules.clone(),
            heard: watch.heard(),
            last: State::default(),
            _watch: watch,
        })
    }

    /// Takes in what either computer told of its files while a pass went on.
    pub(super) fn catches_up(&mut self) {
        if let Some(changes) = self.said.take() {
            self.noticed_there(changes);
        }
        let told = self.files.as_mut();
        let told = told.filter(|f| f.heard.has_changed().unwrap_or(false));
        if let Some(state) = told.map(|f| *f.heard.borrow_and_update()) {
            self.noticed(state);
        }
    }

    /// The files here changed, or how that is noticed.
    pub(super) fn noticed(&mut self, state: State) {
        let last = self.files.as_mut().map(|f| &mut f.last);
        let last = last.map(|last| std::mem::replace(last, state));
        let last = last.unwrap_or_default();
        self.closely |= last.behind != state.behind;
        let more = state.changes != last.changes;
        let changed = more && state.changes > BEGAN;
        if changed || state.stirs != last.stirs {
            // It can be over before the file is left alone.
            self.idle.noticed(Moment::now());
        }
        if changed {
            self.plan.changed();
        } else if more {
            self.plan.may_have_changed();
        }
        let watches = state.slow == Some(Slow::OutOfWatches);
        self.report.slow(&self.facts, state.slow.is_some(), watches);
    }

    /// The same for a pull: how often files changed on the other computer.
    pub(super) fn noticed_there(&mut self, changes: u64) {
        if changes == self.covered {
            return;
        }
        if changes > BEGAN {
            self.idle.noticed(Moment::now());
            self.plan.changed();
        } else {
            self.plan.may_have_changed();
        }
    }
}

pub(super) async fn files_changed(files: &mut Option<Files>) -> State {
    if let Some(f) = files
        && f.heard.changed().await.is_ok()
    {
        return *f.heard.borrow_and_update();
    }
    std::future::pending().await
}
