//! What the host can accept now. Check folded items too, so Accept all
//! never includes a change that happened out of sight.

use super::item::Asked;
use super::seen::{Seen, looks};
use crate::command_text::CommandText;
use crate::model::{CommandId, Project};
use crate::proposals::{Item, Shown, What, groups, ignores, offered, shown, taken};

pub(super) struct Review<'a> {
    pub project: Option<&'a Project>,
    pub change: Option<CommandId>,
    pub shown: Option<Shown>,
    pub layout: Option<groups::Review>,
    pub rules: Option<ignores::Review>,
    /// Of a proposed project, or changes to one.
    project_hash: Option<String>,
    /// It waits for its user to choose a folder, which is no fault of it.
    pub lacks_folder: bool,
    pub cannot: Option<String>,
    /// Why it can't have the name it would be saved by, which a revision
    /// can change.
    pub taken: Option<String>,
}

impl<'a> Review<'a> {
    pub fn new(a: &Asked<'a>, seen: &Seen, at: usize, item: &Item) -> Self {
        let s = a.s;
        let project = s.projects.iter().find(|p| p.id == item.project);
        let shown = shown(a.of, at, &s.projects, &s.me.input_types);
        let change = match &item.what {
            What::Change(c) => Some(c.command),
            What::ChangeChain(c) => Some(c.command),
            _ => None,
        };
        let mut layout = None;
        let mut project_hash = None;
        let mut lacks_folder = false;
        let mut cannot = match (project, &item.what, &shown) {
            (_, What::Project(edit), _) => {
                let chosen = seen.folders.get(&(a.id, at));
                let folder = chosen.map(|c| c.path.as_path());
                lacks_folder = edit.needs_folder() && chosen.is_none();
                match edit.review(item, &s.projects, folder) {
                    Ok(hash) => {
                        project_hash = Some(hash);
                        chosen.and_then(|c| c.problem.clone())
                    }
                    Err(why) => Some(why),
                }
                .filter(|_| item.state.waiting())
            }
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
        let mut rules = None;
        if let Some(p) = project.filter(|_| matches!(item.what, What::Ignores(_))) {
            match ignores::review(p, item, &seen.left_out(a.id, at), &s.me) {
                Ok(view) => {
                    cannot = cannot.or(view.nothing().filter(|_| item.state.waiting()));
                    rules = Some(view);
                }
                Err(why) => cannot = Some(why),
            }
        }
        let named = matches!(
            item.what,
            What::New(_) | What::NewChain(_) | What::Change(_) | What::ChangeChain(_)
        );
        let known = project.zip(shown.as_ref());
        let known = known.filter(|_| named && item.state.waiting());
        let taken = known.and_then(|(p, shown)| {
            let draft = seen.revisions.get(&(a.id, at));
            let label = &draft.map_or(&shown.after, |r| &r.text).label;
            let has = |before: &CommandText| before.label == *label;
            if shown.before.as_ref().is_some_and(has) {
                return None;
            }
            let why = taken(p, label.trim(), change)?;
            Some(match draft {
                Some(_) => format!("{why} Give this one another name, or reject it."),
                None => {
                    format!("{why} Choose Revise to give this one another name, or reject it.")
                }
            })
        });
        Self {
            project,
            change,
            shown,
            layout,
            rules,
            project_hash,
            lacks_folder,
            cannot,
            taken,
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
            .or(self.project_hash.as_ref())
            .or_else(|| self.rules.as_ref().map(|r| &r.hash))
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
        let known = self.cannot.as_ref().or(self.taken.as_ref());
        known.cloned().or_else(draft)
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
