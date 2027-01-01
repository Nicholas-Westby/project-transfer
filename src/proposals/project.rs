//! A proposed project, or changes to one. It names no folder and nobody who
//! may do anything with it: this computer's user chooses the folder in the
//! sheet, and this computer makes every id.

use super::text::{self, tidy_label};
use super::{Item, What, alike, parts};
use crate::model::Project;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectEdit {
    pub create: bool,
    pub name: Option<String>,
    pub description: Option<String>,
    pub add_folder: bool,
}

impl ProjectEdit {
    pub fn needs_folder(&self) -> bool {
        self.create || self.add_folder
    }

    /// What is wrong with its own words, if anything.
    pub(super) fn problem(&self) -> Option<String> {
        if self.create && (self.name.is_none() || self.add_folder) {
            return Some("A new project needs a name and comes with its first folder.".into());
        }
        if self.name.is_none() && self.description.is_none() && !self.add_folder {
            return Some(
                "It changes nothing. Give the project's new \"name\" or \"description\", or \
                 \"add_folder\"."
                    .into(),
            );
        }
        let name = self.name.as_deref();
        if name.is_some_and(|n| n.trim().is_empty()) {
            return Some("The name is empty. Give the project a name.".into());
        }
        name.and_then(text::label)
            .or_else(|| name.and_then(|n| parts::set_off(n).err()))
            .or_else(|| self.description.as_deref().and_then(text::description))
    }

    /// As it is kept and shown: without what nobody sees around its words.
    fn tidied(&self) -> ProjectEdit {
        ProjectEdit {
            name: self.name.as_deref().map(tidy_label),
            description: self.description.as_deref().map(|d| d.trim().to_string()),
            ..self.clone()
        }
    }

    /// Whether `p` has the name and the description it asks for.
    fn is_as(&self, p: &Project) -> bool {
        let same = |new: &Option<String>, now: &str| new.as_deref().is_none_or(|n| n == now);
        !self.needs_folder()
            && same(&self.name, &p.name)
            && same(&self.description, &p.description.text)
    }

    /// A hash of what the sheet shows of it, or why it can't be accepted.
    /// The accept works it out again as it saves: a description that a
    /// transfer brought meanwhile isn't replaced unseen.
    pub fn review(
        &self,
        item: &Item,
        all: &[Project],
        folder: Option<&Path>,
    ) -> Result<String, String> {
        let before = all.iter().find(|p| p.id == item.project);
        match (self.create, before) {
            (true, Some(_)) => return Err("This project is here already. Reject it.".into()),
            (false, None) => {
                return Err("The project is gone from this computer. Reject it.".into());
            }
            _ => {}
        }
        if let Some(other) = self.taken(item, all) {
            return Err(format!(
                "Another project here is called `{other}`. Reject this, or rename that project \
                 first."
            ));
        }
        if self.needs_folder() != folder.is_some() {
            return Err("Choose a folder on this computer before you accept this.".into());
        }
        let was = before.map(|p| (&p.name, &p.description, p.primary, &p.folders));
        let mut hash = blake3::Hasher::new();
        serde_json::to_writer(&mut hash, &(item.project, was, self, folder))
            .map_err(|_| "This folder's name could not be read. Choose another folder.")?;
        Ok(hash.finalize().to_hex().to_string())
    }

    /// The name of another project here that reads like the one it gives.
    fn taken<'p>(&self, item: &Item, all: &'p [Project]) -> Option<&'p str> {
        let name = self.name.as_deref()?;
        let others = all.iter().filter(|p| p.id != item.project);
        others.map(|p| &*p.name).find(|other| alike(other, name))
    }
}

pub(super) fn check(
    edit: &ProjectEdit,
    proposed: &super::ProposedItem,
    here: &super::Here,
    earlier: &[Item],
) -> Result<Item, String> {
    let me = here.me;
    let edit = edit.tidied();
    let now = here.projects.iter().find(|p| p.id == proposed.project);
    let project = match (edit.create, now) {
        (true, _) => crate::model::ProjectId::new_v4(),
        (false, Some(p)) if edit.is_as(p) => {
            return Err(format!(
                "It changes nothing: `{}` is like that already.",
                p.name
            ));
        }
        (false, Some(p)) => p.id,
        (false, None) => {
            return Err(format!(
                "{me} has no such project any more. Ask for the list again."
            ));
        }
    };
    let others = earlier.iter().filter_map(|i| match &i.what {
        What::Project(e) => Some((i.project, e.name.as_deref())),
        _ => None,
    });
    for (other, name) in others {
        if other == project {
            return Err("Put the changes to this project in one item.".into());
        }
        if let (Some(name), Some(new)) = (name, &edit.name)
            && alike(name, new)
        {
            return Err(format!(
                "Another item of the proposal names a project `{name}` already. Give each a \
                 name of its own."
            ));
        }
    }
    let item = Item {
        project,
        note: String::new(),
        reason: text::single_spaced(&proposed.reason),
        what: What::Project(edit.clone()),
        options: Default::default(),
        state: super::State::Waiting,
        rejection_reason: String::new(),
        problem: None,
    };
    // Each paired computer hears the names of the projects here as it is.
    match edit.taken(&item, here.projects) {
        Some(other) => Err(format!(
            "{me} has a project named `{other}` already. Choose another name."
        )),
        None => Ok(item),
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
