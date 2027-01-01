//! What the window keeps of proposals between frames: which were put off
//! and replied to, which one the sheet shows, since when each item has
//! shown as it is, and where the keyboard goes after a decision.

use super::project::Chosen;
use crate::model::{InstanceId, Project};
use crate::proposals::{Decision, ProposalId, Received, Revision, State, What, ignores};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

/// How long an Accept takes no click or key after what it accepts first
/// shows or changes: long enough that a click or a key meant for what was
/// there before lands on nothing.
pub const SETTLE_SECS: f64 = 1.0;

/// What an Accept says while it waits, to the pointer and a screen reader.
pub const SETTLING: &str = "Accept takes no click or key for a second after what it accepts \
                            shows or changes, or after the window comes to the front, so that \
                            nothing meant for something else lands on it.";

/// A proposal the sheet shows, and who made it.
#[derive(Clone)]
pub struct Showing {
    pub id: ProposalId,
    pub from: InstanceId,
    pub from_name: String,
}

/// A decision on its way to the core, for the keyboard to follow.
#[derive(Clone, Debug, PartialEq)]
pub struct After {
    id: ProposalId,
    /// The item decided by its own buttons. None for all that waited.
    at: Option<usize>,
    /// How each item was then. A problem an item had before its user
    /// decided again says nothing of how the new decision went.
    was: Vec<(State, Option<String>)>,
}

impl After {
    pub fn new(p: &Received, at: Option<usize>) -> Self {
        let was = p.items.iter().map(|i| (i.state, i.problem.clone()));
        After {
            id: p.id,
            at,
            was: was.collect(),
        }
    }

    /// Whether the decision on the item at `at` came back with a problem.
    fn failed(&self, p: &Received, at: usize) -> bool {
        let item = &p.items[at];
        let before = self.was.get(at).and_then(|(_, problem)| problem.as_ref());
        item.state.waiting() && item.problem.is_some() && item.problem.as_ref() != before
    }
}

/// An item with some of it on the window.
struct Shows {
    /// What it shows, as a hash.
    what: u64,
    /// Since when, in the window's seconds.
    since: f64,
    /// It has shown so for SETTLE_SECS, and may go out of sight.
    settled: bool,
}

#[derive(Default)]
pub struct Seen {
    /// Put off with "Decide later" or Escape, until the inbox brings them
    /// back.
    pub later: HashSet<ProposalId>,
    /// The reply being typed to each.
    pub reply: HashMap<ProposalId, String>,
    /// Why each item is rejected, as its user types it.
    pub reasons: HashMap<(ProposalId, usize), String>,
    /// The folders its user chose for proposed projects.
    pub folders: HashMap<(ProposalId, usize), Chosen>,
    /// The proposal the sheet shows, while it does.
    pub showing: Option<Showing>,
    /// One that went while it showed, other than by this computer's
    /// user's decision: the sheet says so until they go on.
    pub went: Option<Showing>,
    pub revisions: HashMap<(ProposalId, usize), Revision>,
    /// The lines of proposed ignore rules that its user unticked.
    pub without: HashMap<(ProposalId, usize), BTreeSet<usize>>,
    /// At most one item per proposal. None means the user folded it.
    pub expanded: HashMap<ProposalId, Option<usize>>,
    /// The last version of each waiting item shown in full for a second.
    pub reviewed: HashMap<(ProposalId, usize), u64>,
    /// Since when each item has shown as it does now.
    since: HashMap<(ProposalId, usize), Shows>,
    /// Once what was decided shows, the keyboard goes on to the next item
    /// still waiting, or to the first that came back with a problem.
    pub after: Option<After>,
    /// The item the keyboard goes to this frame.
    pub focus: Option<(ProposalId, usize)>,
    /// What was last decided, said in the sheet.
    pub said: Option<(ProposalId, String)>,
}

impl Seen {
    /// Leaves out what is about proposals that no longer wait.
    pub fn keep(&mut self, waiting: &[Received]) {
        let waits = |id: &ProposalId| waiting.iter().any(|p| p.id == *id);
        self.later.retain(waits);
        self.reply.retain(|id, _| waits(id));
        self.reasons.retain(|(id, _), _| waits(id));
        self.folders.retain(|(id, _), _| waits(id));
        self.revisions.retain(|(id, at), _| {
            waiting
                .iter()
                .find(|p| p.id == *id)
                .and_then(|p| p.items.get(*at))
                .is_some_and(|i| i.state.waiting())
        });
        self.without.retain(|(id, _), _| waits(id));
        self.expanded.retain(|id, _| waits(id));
        self.reviewed.retain(|(id, _), _| waits(id));
        self.since.retain(|(id, _), _| waits(id));
        self.after.take_if(|a| !waits(&a.id));
        if self.said.as_ref().is_some_and(|(id, _)| !waits(id)) {
            self.said = None;
        }
    }

    /// To reject the item at `at`, for the reason its user typed, if any.
    pub fn reject(&self, id: ProposalId, at: usize) -> Decision {
        Decision::Reject(self.reasons.get(&(id, at)).cloned().unwrap_or_default())
    }

    pub fn left_out(&self, id: ProposalId, at: usize) -> Vec<usize> {
        let without = self.without.get(&(id, at));
        without.into_iter().flatten().copied().collect()
    }

    pub fn decision(&self, p: &Received, at: usize, s: &crate::core::UiState) -> Decision {
        let key = (p.id, at);
        let item = &p.items[at];
        if let What::Project(edit) = &item.what {
            let folder = self.folders.get(&key).map(|c| c.path.clone());
            let shown = edit
                .review(item, &s.projects, folder.as_deref())
                .unwrap_or_default();
            return Decision::Project { shown, folder };
        }
        if matches!(item.what, What::Ignores(_)) {
            let without = self.left_out(p.id, at);
            let project = s.projects.iter().find(|x| x.id == item.project);
            let view = project.and_then(|x| ignores::review(x, item, &without, &s.me).ok());
            let shown = view.map(|v| v.hash).unwrap_or_default();
            return Decision::Rules { shown, without };
        }
        let hash = || match p.items[at].what {
            What::Groups(_) => crate::proposals::groups::review(p, at, &s.projects, &s.me)
                .ok()
                .map(|v| v.hash),
            _ => crate::proposals::shown(p, at, &s.projects, &s.me.input_types).map(|v| v.hash),
        };
        match self.revisions.get(&key) {
            Some(r) => Decision::Revise(Box::new(r.clone())),
            None => Decision::Accept {
                shown: hash().unwrap_or_default(),
            },
        }
    }

    /// The sheet shows no proposal this frame, or nobody can see it: each
    /// item shows anew, and waits its second again, when it next does.
    pub fn unshown(&mut self) {
        self.since.clear();
    }

    /// Whether item `at` of proposal `id`, which shows `what` (a hash of
    /// it) at `now`, has shown so for SETTLE_SECS: if not, the seconds left,
    /// or none while nothing of it is `in_sight`. The sheet may have been
    /// scrolled past it, and nobody has read what never was on the window.
    pub fn settled(
        &mut self,
        (id, at): (ProposalId, usize),
        what: u64,
        now: f64,
        in_sight: bool,
    ) -> Result<(), Option<f64>> {
        let was = self.since.get(&(id, at)).filter(|s| s.what == what);
        if was.is_some_and(|s| s.settled) {
            return Ok(());
        }
        if !in_sight {
            self.since.remove(&(id, at));
            return Err(None);
        }
        let since = was.map_or(now, |s| s.since);
        let left = SETTLE_SECS - (now - since);
        let settled = left <= 0.0;
        let shows = Shows {
            what,
            since,
            settled,
        };
        self.since.insert((id, at), shows);
        match settled {
            true => Ok(()),
            false => Err(Some(left)),
        }
    }

    /// Once what was decided shows: the item the keyboard goes on to, and
    /// what was decided, in words. Nothing while the decision is on its
    /// way.
    pub fn moved_on(&mut self, p: &Received, name: impl Fn(usize) -> String) {
        let Some(after) = self.after.clone().filter(|a| a.id == p.id) else {
            return;
        };
        match after.at {
            Some(at) => self.moved_on_from(p, &after, at, name),
            None => self.back_from_all(p, &after),
        }
    }

    /// From the item at `at`, decided by its own buttons, to the next still
    /// waiting, after it or else before it. One that came back with a
    /// problem says why where the keyboard is.
    fn moved_on_from(
        &mut self,
        p: &Received,
        after: &After,
        at: usize,
        name: impl Fn(usize) -> String,
    ) {
        let gone = at >= p.items.len();
        if gone || after.failed(p, at) {
            self.after = None;
            return;
        }
        let item = &p.items[at];
        if item.state.waiting() {
            return;
        }
        self.after = None;
        let waiting = |i: &usize| p.items[*i].state.waiting();
        let next = (at + 1..p.items.len()).chain(0..at).find(waiting);
        self.go_to(p.id, next);
        let did = match item.state {
            State::Accepted { .. } | State::Applied => "accepted",
            _ => "rejected",
        };
        let left = p.items.iter().filter(|i| i.state.waiting()).count();
        let still = match left {
            1 => "1 item still waits.".to_string(),
            n => format!("{n} items still wait."),
        };
        self.said = Some((p.id, format!("You {did} {}. {still}", name(at))));
    }

    /// All were accepted but for some that came back with a problem: the
    /// first of those opens, as its reason shows nowhere else.
    fn back_from_all(&mut self, p: &Received, after: &After) {
        let failed: Vec<usize> = (0..p.items.len()).filter(|i| after.failed(p, *i)).collect();
        let Some(first) = failed.first() else {
            return;
        };
        self.after = None;
        self.go_to(p.id, Some(*first));
        if p.items.len() == 1 {
            return;
        }
        let accepted = { p.items.iter().zip(&after.was) }
            .filter(|(now, (before, _))| before.waiting() && !now.state.waiting())
            .count();
        let did = match accepted {
            0 => String::new(),
            1 => "You accepted 1 item. ".into(),
            n => format!("You accepted {n} items. "),
        };
        let still = match failed.len() {
            1 => "1 item could not be accepted and still waits.".to_string(),
            n => format!("{n} items could not be accepted and still wait."),
        };
        self.said = Some((p.id, format!("{did}{still}")));
    }

    fn go_to(&mut self, id: ProposalId, item: Option<usize>) {
        self.unshown();
        self.expanded.insert(id, item);
        self.focus = item.map(|at| (id, at));
    }
}

/// A hash of what an item shows that can change while it waits: the
/// command as it is and would be, and where it runs and for whom.
pub fn looks(
    shown: Option<&String>,
    project: Option<&Project>,
    revision: Option<&Revision>,
    problem: Option<&str>,
) -> u64 {
    let mut h = DefaultHasher::new();
    shown.hash(&mut h);
    problem.hash(&mut h);
    if let Some(p) = project {
        p.name.hash(&mut h);
        p.primary.hash(&mut h);
        p.folders.iter().for_each(|f| f.local_path.hash(&mut h));
    }
    revision.map(Revision::reviewed).hash(&mut h);
    h.finish()
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;
