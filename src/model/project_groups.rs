//! The groups of the project list, such as an archive. This computer's own,
//! as the order of the list is: no transfer carries them, and which group a
//! project is in changes nothing but where the list shows it. A project in
//! none of them is in Main, which is always there and has no entry here.

use super::ProjectId;
use crate::plain;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What the list calls the projects in no group.
pub const MAIN: &str = "Main";
/// The group the app suggests by itself.
pub const ARCHIVE: &str = "Archive";
/// The longest name of a group, in characters.
pub const MAX_NAME: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectGroups {
    pub groups: Vec<ProjectGroup>,
    /// The group the list shows. None is Main.
    pub shown: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectGroup {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub projects: Vec<ProjectId>,
}

/// One change of the groups, as the window asks for it.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupEdit {
    /// A new group with `projects` taken from wherever they are.
    Create {
        id: Uuid,
        name: String,
        projects: Vec<ProjectId>,
    },
    Rename(Uuid, String),
    /// Its projects go back to Main.
    Delete(Uuid),
    /// One place up among the groups, or down. Main stays first.
    Shift(Uuid, bool),
    /// To a group, or to Main.
    Move(Vec<ProjectId>, Option<Uuid>),
    /// Has the list show a group, or Main.
    Show(Option<Uuid>),
}

impl ProjectGroups {
    pub fn get(&self, id: Uuid) -> Option<&ProjectGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// The group the list shows, or None for Main, also where a file names
    /// a group that isn't there.
    pub fn showing(&self) -> Option<&ProjectGroup> {
        self.shown.and_then(|id| self.get(id))
    }

    /// The group `project` is in, or None for Main.
    pub fn of(&self, project: ProjectId) -> Option<Uuid> {
        let holds = |g: &&ProjectGroup| g.projects.contains(&project);
        self.groups.iter().find(holds).map(|g| g.id)
    }

    /// Whether the list shows `project` while it shows what it does now.
    pub fn lists(&self, project: ProjectId) -> bool {
        self.of(project) == self.showing().map(|g| g.id)
    }

    pub fn named(&self, name: &str) -> Option<&ProjectGroup> {
        self.groups.iter().find(|g| same(&g.name, name))
    }

    /// Why `name` won't do for a group, or for the group `of` as its new
    /// name.
    pub fn problem(&self, name: &str, of: Option<Uuid>) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return Some("Enter a name for the group.".into());
        }
        if name.chars().count() > MAX_NAME || plain::name(name) != name {
            return Some(format!(
                "Use up to {MAX_NAME} visible characters for the name."
            ));
        }
        if same(name, MAIN) {
            return Some(format!(
                "{MAIN} is the group every project starts in. Choose another name."
            ));
        }
        let taken = self.named(name).filter(|g| Some(g.id) != of)?;
        Some(format!(
            "There is already a group called {}. Choose another name.",
            taken.name
        ))
    }

    /// Makes the change, or says why it can't and leaves all as it was.
    pub fn apply(&mut self, edit: GroupEdit) -> Result<(), String> {
        const GONE: &str = "That group is gone. Choose another one.";
        match edit {
            GroupEdit::Create { id, name, projects } => {
                if let Some(why) = self.problem(&name, None) {
                    return Err(why);
                }
                self.take(&projects);
                self.groups.push(ProjectGroup {
                    id,
                    name: name.trim().to_owned(),
                    projects,
                });
            }
            GroupEdit::Rename(id, name) => {
                if let Some(why) = self.problem(&name, Some(id)) {
                    return Err(why);
                }
                let group = self.groups.iter_mut().find(|g| g.id == id).ok_or(GONE)?;
                group.name = name.trim().to_owned();
            }
            GroupEdit::Delete(id) => {
                self.groups.retain(|g| g.id != id);
                if self.shown == Some(id) {
                    self.shown = None;
                }
            }
            GroupEdit::Shift(id, up) => {
                let at = self.groups.iter().position(|g| g.id == id).ok_or(GONE)?;
                let to = if up { at.checked_sub(1) } else { Some(at + 1) };
                if let Some(to) = to.filter(|to| *to < self.groups.len()) {
                    self.groups.swap(at, to);
                }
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

    /// Takes `projects` out of every group.
    pub fn take(&mut self, projects: &[ProjectId]) {
        for g in &mut self.groups {
            g.projects.retain(|p| !projects.contains(p));
        }
    }

    /// `old` goes by the id `now`, and stays where it was.
    pub fn follow(&mut self, old: ProjectId, now: ProjectId) {
        if self.of(old).is_none() {
            return;
        }
        for g in &mut self.groups {
            g.projects.retain(|p| *p != now);
            for p in g.projects.iter_mut().filter(|p| **p == old) {
                *p = now;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

#[cfg(test)]
#[path = "project_groups_tests.rs"]
mod tests;
