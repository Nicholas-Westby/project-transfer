//! What the window keeps of proposals between frames: which were put off,
//! chimed for and replied to, which one the sheet shows, since when each
//! item has shown as it is, and where the keyboard goes after a decision.

use crate::model::{InstanceId, Project};
use crate::proposals::{Decision, ProposalId, Received, Revision, What};
use std::collections::{HashMap, HashSet};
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

#[derive(Default)]
pub struct Seen {
    /// Put off with "Decide later" or Escape, until "Review proposed
    /// commands" brings them back.
    pub later: HashSet<ProposalId>,
    /// The ones the chime played for.
    pub chimed: HashSet<ProposalId>,
    /// The reply being typed to each.
    pub reply: HashMap<ProposalId, String>,
    /// The proposal the sheet shows, while it does.
    pub showing: Option<Showing>,
    /// One that went while it showed, other than by this computer's
    /// user's decision: the sheet says so until they go on.
    pub went: Option<Showing>,
    pub revisions: HashMap<(ProposalId, usize), Revision>,
    pub expanded: HashSet<(ProposalId, usize)>,
    /// Since when each item has shown as it does now: what it showed, as
    /// a hash, and when, in the window's seconds.
    since: HashMap<(ProposalId, usize), (u64, f64)>,
    /// An item decided by its own buttons: once it shows decided, the
    /// keyboard goes on to the next one still waiting.
    pub after: Option<(ProposalId, usize)>,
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
        self.chimed.retain(waits);
        self.reply.retain(|id, _| waits(id));
        self.revisions.retain(|(id, at), _| {
            waiting
                .iter()
                .find(|p| p.id == *id)
                .and_then(|p| p.items.get(*at))
                .is_some_and(|i| i.state.waiting())
        });
        self.expanded.retain(|(id, _)| waits(id));
        self.since.retain(|(id, _), _| waits(id));
        if self.after.is_some_and(|(id, _)| !waits(&id)) {
            self.after = None;
        }
        if self.said.as_ref().is_some_and(|(id, _)| !waits(id)) {
            self.said = None;
        }
    }

    pub fn decision(&self, p: &Received, at: usize, s: &crate::core::UiState) -> Decision {
        let key = (p.id, at);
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
    /// it) at `now`, has shown so for SETTLE_SECS: if not, the seconds left.
    pub fn settled(
        &mut self,
        (id, at): (ProposalId, usize),
        what: u64,
        now: f64,
    ) -> Result<(), f64> {
        let since = self.since.entry((id, at)).or_insert((what, now));
        if since.0 != what {
            *since = (what, now);
        }
        let left = SETTLE_SECS - (now - since.1);
        match left <= 0.0 {
            true => Ok(()),
            false => Err(left),
        }
    }

    /// Once the item decided by its own buttons shows decided: the next
    /// item still waiting, after it or else before it, for the keyboard,
    /// and what was decided, in words. Nothing while the decision is on
    /// its way, and nothing more once it came back with a problem.
    pub fn moved_on(&mut self, p: &Received, name: impl Fn(usize) -> String) {
        let Some((id, at)) = self.after.filter(|(id, _)| *id == p.id) else {
            return;
        };
        let Some(item) = p.items.get(at) else {
            self.after = None;
            return;
        };
        if item.problem.is_some() {
            self.after = None;
            return;
        }
        if item.state.waiting() {
            return;
        }
        self.after = None;
        self.unshown();
        let waiting = |i: &usize| p.items[*i].state.waiting();
        let next = (at + 1..p.items.len()).chain(0..at).find(waiting);
        self.focus = next.map(|n| (id, n));
        let did = match item.state {
            crate::proposals::State::Accepted { .. } | crate::proposals::State::GroupsAccepted => {
                "accepted"
            }
            _ => "rejected",
        };
        let left = p.items.iter().filter(|i| i.state.waiting()).count();
        let still = match left {
            1 => "1 item still waits.".to_string(),
            n => format!("{n} items still wait."),
        };
        self.said = Some((id, format!("You {did} {}. {still}", name(at))));
    }
}

/// A hash of what an item shows that can change while it waits: the
/// command as it is and would be, and where it runs and for whom.
pub fn looks(
    shown: Option<&String>,
    project: Option<&Project>,
    revision: Option<&Revision>,
) -> u64 {
    let mut h = DefaultHasher::new();
    shown.hash(&mut h);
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
