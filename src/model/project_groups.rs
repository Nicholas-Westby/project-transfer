//! The groups of the project list, such as an archive, and the groups in
//! them. This computer's own, as the order of the list is: no transfer
//! carries them, and which group a project is in changes nothing but where
//! the list shows it. The list shows one group with all that is in it. A
//! project in none of them is in Main, which is always there and has no
//! entry here.

use super::ProjectId;
use super::outline::{self, Nested, same};
use crate::plain;
use serde::{Deserialize, Deserializer, Serialize};
use std::ops::Not;
use uuid::Uuid;

mod edit;

pub use edit::GroupEdit;

/// What the list calls the projects in no group.
pub const MAIN: &str = "Main";
/// The group the app suggests by itself.
pub const ARCHIVE: &str = "Archive";
/// The longest name of a group, in characters.
pub const MAX_NAME: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectGroups {
    #[serde(deserialize_with = "settled")]
    pub groups: Vec<ProjectGroup>,
    /// The group the list shows. None is Main.
    pub shown: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectGroup {
    pub id: Uuid,
    pub name: String,
    /// The ones right in it, not in a group in it.
    #[serde(default)]
    pub projects: Vec<ProjectId>,
    /// How many groups it is in (`outline`).
    #[serde(default, skip_serializing_if = "super::groups::outermost")]
    pub depth: usize,
    /// Under its heading in the list of the one it is in, nothing shows.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub folded: bool,
}

impl Nested for ProjectGroup {
    fn name(&self) -> &str {
        &self.name
    }
    fn set_name(&mut self, name: String) {
        self.name = name;
    }
    fn depth(&self) -> usize {
        self.depth
    }
    fn set_depth(&mut self, depth: usize) {
        self.depth = depth;
    }
}

/// A group as the list shows it: the one it shows, or one in that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// None is Main.
    pub id: Option<Uuid>,
    /// How deep it is in the one that shows, which is 0 and has no heading.
    pub level: usize,
    /// Its heading shows, as it is in no folded one.
    pub heads: bool,
    /// So do its projects.
    pub open: bool,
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

    /// Whether the list shows `project` while it shows what it does now,
    /// also under a heading that is folded.
    pub fn lists(&self, project: ProjectId) -> bool {
        self.holds(self.showing().map(|g| g.id), project)
    }

    /// Whether `project` is in the group `id` or in one in that, or in
    /// Main.
    pub fn holds(&self, id: Option<Uuid>, project: ProjectId) -> bool {
        let of = self.of(project);
        match id.and_then(|id| self.at(id)) {
            Some(at) => {
                let all = &self.groups[at..outline::end(&self.groups, at)];
                all.iter().any(|g| Some(g.id) == of)
            }
            None => of.is_none(),
        }
    }

    pub fn at(&self, id: Uuid) -> Option<usize> {
        self.groups.iter().position(|g| g.id == id)
    }

    /// The names on the way to a group, `Work > Clients`, or Main.
    pub fn full_name(&self, id: Option<Uuid>) -> String {
        let at = id.and_then(|id| self.at(id));
        at.map_or(MAIN.into(), |at| outline::full_name(&self.groups, at))
    }

    /// The groups right in `id`, or the ones in no other.
    pub fn inside(&self, id: Option<Uuid>) -> Vec<&ProjectGroup> {
        let within = match id {
            Some(id) => match self.at(id) {
                Some(at) => Some(at),
                None => return Vec::new(),
            },
            None => None,
        };
        let all = outline::children(&self.groups, within);
        all.into_iter().map(|i| &self.groups[i]).collect()
    }

    /// Whether there are groups in the group `id`.
    pub fn leads_on(&self, id: Uuid) -> bool {
        !self.inside(Some(id)).is_empty()
    }

    /// The groups that `id` is in, from the outermost, and itself.
    pub fn way(&self, id: Option<Uuid>) -> Vec<Uuid> {
        let Some(at) = id.and_then(|id| self.at(id)) else {
            return Vec::new();
        };
        let all = outline::path(&self.groups, at);
        all.into_iter().map(|i| self.groups[i].id).collect()
    }

    /// The group that `id` is in.
    pub fn around(&self, id: Uuid) -> Option<Uuid> {
        let up = outline::parent(&self.groups, self.at(id)?)?;
        Some(self.groups[up].id)
    }

    /// Whether the group `id` can go into `to`, or into none.
    pub fn fits(&self, id: Uuid, to: Option<Uuid>) -> bool {
        let Some(at) = self.at(id) else {
            return false;
        };
        let into = match to {
            Some(to) => match self.at(to) {
                Some(into) => Some(into),
                None => return false,
            },
            None => None,
        };
        let taken = || {
            let mut beside = self.inside(to).into_iter().filter(|g| g.id != id);
            beside.any(|g| same(&g.name, &self.groups[at].name))
        };
        outline::fits(&self.groups, at, into) && !taken()
    }

    /// Whether another group can be made in `id`.
    pub fn takes_groups(&self, id: Uuid) -> bool {
        self.get(id).is_some_and(|g| g.depth + 1 < outline::LEVELS)
    }

    /// The group that shows and the ones in it, in the order of the list.
    pub fn parts(&self) -> Vec<Part> {
        let Some(first) = self.showing().and_then(|g| self.at(g.id)) else {
            let main = Part {
                id: None,
                level: 0,
                heads: true,
                open: true,
            };
            return vec![main];
        };
        let all = &self.groups[first..outline::end(&self.groups, first)];
        // Where a folded one is, and all that is deeper goes with it.
        let mut folded = None;
        let part = |(n, g): (usize, &ProjectGroup)| {
            let heads = folded.is_none_or(|depth| g.depth <= depth);
            let open = heads && (n == 0 || !g.folded);
            if heads {
                folded = (!open).then_some(g.depth);
            }
            Part {
                id: Some(g.id),
                level: g.depth - all[0].depth,
                heads,
                open,
            }
        };
        all.iter().enumerate().map(part).collect()
    }

    /// The first group of that name, whatever it is in.
    pub fn named(&self, name: &str) -> Option<&ProjectGroup> {
        self.groups.iter().find(|g| same(&g.name, name))
    }

    /// Why `name` won't do for a new group in `into`, or for the group `of`
    /// as its new name.
    pub fn problem(&self, name: &str, of: Option<Uuid>, into: Option<Uuid>) -> Option<String> {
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
        let within = of.map_or(into, |of| self.around(of));
        let mut beside = self.inside(within).into_iter();
        let taken = beside.find(|g| Some(g.id) != of && same(&g.name, name))?;
        let place = within.map(|_| format!(" in {}", self.full_name(within)));
        Some(format!(
            "There is already a group called {}{}. Choose another name.",
            taken.name,
            place.unwrap_or_default()
        ))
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

/// The groups of a file that anything may have written.
fn settled<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<ProjectGroup>, D::Error> {
    let mut groups = Vec::deserialize(from)?;
    outline::mend(&mut groups);
    Ok(groups)
}

#[cfg(test)]
#[path = "project_groups_tests.rs"]
mod tests;
