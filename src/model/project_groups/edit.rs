//! The changes of the project groups, each made whole or refused with why.

use super::super::ProjectId;
use super::super::outline;
use super::{ProjectGroup, ProjectGroups};
use uuid::Uuid;

/// One change of the groups, as the window asks for it.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupEdit {
    /// A new group, in another one or in none, with `projects` taken from
    /// wherever they are.
    Create {
        id: Uuid,
        name: String,
        into: Option<Uuid>,
        projects: Vec<ProjectId>,
    },
    Rename(Uuid, String),
    /// What is in it goes to the group it was in, or to Main.
    Delete(Uuid),
    /// One place up among the groups beside it, or down.
    Shift(Uuid, bool),
    /// With all that is in it into another group, or out of all.
    Put(Uuid, Option<Uuid>),
    /// Under its heading, whether what is in it shows.
    Fold(Uuid, bool),
    /// To a group, or to Main.
    Move(Vec<ProjectId>, Option<Uuid>),
    /// Has the list show a group, or Main.
    Show(Option<Uuid>),
}

impl ProjectGroups {
    /// Makes the change, or says why it can't and leaves all as it was.
    pub fn apply(&mut self, edit: GroupEdit) -> Result<(), String> {
        const GONE: &str = "That group is gone. Choose another one.";
        const DEEP: &str = "That is too deep. Choose a group further out.";
        match edit {
            GroupEdit::Create {
                id,
                name,
                into,
                projects,
            } => {
                if let Some(why) = self.problem(&name, None, into) {
                    return Err(why);
                }
                let (at, depth) = match into {
                    Some(into) => {
                        let up = self.at(into).ok_or(GONE)?;
                        (outline::end(&self.groups, up), self.groups[up].depth + 1)
                    }
                    None => (self.groups.len(), 0),
                };
                if depth >= outline::LEVELS {
                    return Err(DEEP.into());
                }
                self.take(&projects);
                let made = ProjectGroup {
                    id,
                    name: name.trim().to_owned(),
                    projects,
                    depth,
                    folded: false,
                };
                self.groups.insert(at, made);
            }
            GroupEdit::Rename(id, name) => {
                if let Some(why) = self.problem(&name, Some(id), None) {
                    return Err(why);
                }
                let at = self.at(id).ok_or(GONE)?;
                self.groups[at].name = name.trim().to_owned();
            }
            GroupEdit::Delete(id) => {
                let Some(at) = self.at(id) else {
                    return Ok(());
                };
                let up = self.around(id);
                let gone = outline::remove(&mut self.groups, at);
                if let Some(up) = up.and_then(|up| self.at(up)) {
                    self.groups[up].projects.extend(gone.projects);
                }
                if self.shown == Some(id) {
                    self.shown = up;
                }
            }
            GroupEdit::Shift(id, up) => {
                let at = self.at(id).ok_or(GONE)?;
                let around = outline::parent(&self.groups, at);
                let beside = outline::children(&self.groups, around);
                let place = beside.iter().position(|i| *i == at).unwrap_or_default();
                let to = if up {
                    place.checked_sub(1)
                } else {
                    Some(place + 1)
                };
                if let Some(to) = to.filter(|to| *to < beside.len()) {
                    outline::reorder(&mut self.groups, at, to);
                }
            }
            GroupEdit::Put(id, to) => {
                let at = self.at(id).ok_or(GONE)?;
                let into = to.map(|to| self.at(to).ok_or(GONE)).transpose()?;
                if !self.fits(id, to) {
                    let why = self.problem(&self.groups[at].name, None, to);
                    return Err(why.unwrap_or(DEEP.into()));
                }
                outline::put(&mut self.groups, at, into);
            }
            GroupEdit::Fold(id, folded) => {
                let at = self.at(id).ok_or(GONE)?;
                self.groups[at].folded = folded;
            }
            GroupEdit::Move(projects, to) => {
                if to.is_some_and(|id| self.get(id).is_none()) {
                    return Err(GONE.into());
                }
                self.take(&projects);
                if let Some(g) = self.groups.iter_mut().find(|g| Some(g.id) == to) {
                    g.projects.extend(projects);
                }
            }
            GroupEdit::Show(to) => {
                if to.is_some_and(|id| self.get(id).is_none()) {
                    return Err(GONE.into());
                }
                self.shown = to;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
