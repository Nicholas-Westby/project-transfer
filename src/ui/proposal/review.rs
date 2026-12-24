//! What the host can accept now. Check folded items too, so Accept all
//! never includes a change that happened out of sight.

use super::item::Asked;
use super::seen::{Seen, looks};
use crate::model::{CommandId, Project};
use crate::proposals::{Item, Shown, What, groups, offered, shown};

pub(super) struct Review<'a> {
    pub project: Option<&'a Project>,
    pub change: Option<CommandId>,
    pub shown: Option<Shown>,
    pub layout: Option<groups::Review>,
    pub cannot: Option<String>,
}

impl<'a> Review<'a> {
    pub fn new(a: &Asked<'a>, at: usize, item: &Item) -> Self {
        let s = a.s;
        let project = s.projects.iter().find(|p| p.id == item.project);
        let shown = shown(a.of, at, &s.projects, &s.me.input_types);
        let change = match &item.what {
            What::Change(c) => Some(c.command),
            What::ChangeChain(c) => Some(c.command),
            _ => None,
        };
        let mut layout = None;
        let mut cannot = match (project, &item.what, &shown) {
            (None, _, _) => Some("Its project is gone from this computer. Reject it.".to_string()),
            (Some(_), What::Delete { command: id, .. }, _)
                if item.state.waiting() && offered(&s.projects, item, *id, a.from).is_none() =>
            {
                Some(
                    "This command is gone or no longer offered to that computer. Reject the deletion."
                        .into(),
                )
            }
            (Some(_), What::Change(_) | What::ChangeChain(_), None) => {
                Some("The command it changes is gone from this computer. Reject it.".to_string())
            }
            (_, _, Some(_))
                if item.state.waiting()
                    && change.is_some_and(|id| offered(&s.projects, item, id, a.from).is_none()) =>
            {
                Some("This command is no longer offered to that computer. Reject the change.".into())
            }
            (_, _, Some(sh)) => sh.unacceptable(),
            _ => None,
        };
        if project.is_some() && item.state.waiting() && matches!(item.what, What::Groups(_)) {
            match groups::review(a.of, at, &s.projects, &s.me) {
                Ok(view) => layout = Some(view),
                Err(why) => cannot = Some(why),
            }
        }
        Self {
            project,
            change,
            shown,
            layout,
            cannot,
        }
    }

    pub fn waits(&self) -> Option<String> {
        match &self.layout {
            Some(layout) => layout.waits(),
            None => self.shown.as_ref()?.chain.as_ref()?.waits(),
        }
    }

    pub fn looks(&self, a: &Asked, seen: &Seen, at: usize) -> u64 {
        let hash = self
            .layout
            .as_ref()
            .map(|l| &l.hash)
            .or_else(|| self.shown.as_ref().map(|s| &s.hash));
        looks(
            hash,
            self.project,
            seen.revisions.get(&(a.id, at)),
            a.of.items[at].problem.as_deref(),
        )
    }

    /// Why it can't be accepted as it stands, revised or not. A draft can
    /// cease to be valid when its input types change.
    pub fn blocked(&self, a: &Asked, seen: &Seen, at: usize) -> Option<String> {
        let draft = || {
            let r = seen.revisions.get(&(a.id, at))?;
            let types = &a.s.me.input_types;
            r.check(&a.of.items[at].what, self.shown.as_ref()?, types)
                .err()
        };
        self.cannot.clone().or_else(draft)
    }

    /// Whether its user has read it as it is now.
    pub fn reviewed(&self, a: &Asked, seen: &mut Seen, at: usize) -> bool {
        let key = (a.id, at);
        let Some(&was) = seen.reviewed.get(&key) else {
            return false;
        };
        if self.blocked(a, seen, at).is_none() && was == self.looks(a, seen, at) {
            return true;
        }
        seen.reviewed.remove(&key);
        false
    }
}
