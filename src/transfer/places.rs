//! Where a pull's folders are on this computer. The preview goes by this,
//! and so does the control API's list, which says where a pull would
//! write before a program asks for one: one way of working it out, so
//! the list can't name another place than the pull takes.

use super::home;
use super::link::{self, Link};
use super::projects::{check_names_for, default_path};
use crate::model::{Folder, Os, Project, ProjectId};
use crate::protocol::{ProjectSummary, RemoteFolder, RemoteProject};
use crate::remote_commands::placed_by_user;
use std::path::{Path, PathBuf};

/// What a pull's folders are placed by.
pub struct Placing<'a> {
    /// This computer's projects, as they are once a match with the other
    /// computer's project is saved.
    pub projects: &'a [Project],
    /// The project, by the id the other computer has for it.
    pub project: ProjectId,
    /// What the other computer says of the project.
    pub info: &'a RemoteProject,
    pub projects_folder: &'a Path,
    /// This computer's home, where a folder new to it may go to the place
    /// the other computer keeps its own. None for a pull nobody looks
    /// over, which puts every new folder under the Projects folder.
    pub home: Option<&'a Path>,
    pub peer: &'a str,
}

/// Fails where this computer couldn't hold one of the project's folders
/// under its name: a pull then stops before it compares anything.
pub fn check_names(info: &RemoteProject) -> anyhow::Result<()> {
    let names: Vec<&str> = info.folders.iter().map(|f| f.name.as_str()).collect();
    check_names_for(&names, Os::current(), "This computer")
}

/// One of a pull's folders, placed.
pub struct Placed<'a> {
    /// The folder this computer's project has under that id, if any.
    pub known: Option<&'a Folder>,
    pub path: PathBuf,
    /// The project had no place for it: the pull makes `path`, or takes
    /// the folder that is there already.
    pub new: bool,
}

impl<'a> Placing<'a> {
    /// Where the other computer's folder `rf` is on this one, or why a
    /// pull leaves it out.
    pub fn of(&self, rf: &RemoteFolder) -> Result<Placed<'a>, String> {
        let local = self.projects.iter().find(|p| p.id == self.project);
        let known = local.and_then(|p| p.folders.iter().find(|f| f.id == rf.id));
        if let Some(path) = known.and_then(|f| f.local_path.clone()) {
            let new = false;
            return Ok(Placed { known, path, new });
        }
        // A default goes by where the other computer keeps the folder,
        // which mustn't decide what is read or run here.
        if let Some(why) = local.and_then(|p| placed_by_user(self.projects, p, rf.id)) {
            let how = match known {
                Some(_) => "Choose a folder for it in the project".to_string(),
                None => format!(
                    "Sync details with {} to add it, choose a folder for it in the project",
                    self.peer
                ),
            };
            return Err(format!(
                "It has no place on this computer yet, and {why}, so only you choose one. \
                 {how}, then pull again."
            ));
        }
        let hint = rf.home_hint.as_deref();
        let hint = hint.and_then(|h| home::resolve(self.home, h));
        let path = default_path(
            self.projects_folder,
            self.projects,
            self.project,
            &self.info.name,
            rf.id,
            &rf.name,
            self.info.folders.len() > 1,
            hint.as_deref(),
        )?;
        let new = true;
        Ok(Placed { known, path, new })
    }
}

/// A folder a pull would write to, for the list.
#[derive(Clone, Debug, PartialEq)]
pub struct WritesTo {
    /// The folder's name on this computer.
    pub name: String,
    pub path: PathBuf,
    /// See `Placed::new`.
    pub new: bool,
}

/// Where a pull nobody looks over (`unattended`) would write each folder
/// of the other computer's project `theirs`, by what that computer says
/// now: `list` its projects, and `info` that one. It takes the steps
/// such a pull takes: the project here it is asked for
/// (`link::here_for`), the match (`link::plan`), the check of the folders'
/// names, and a place for each folder the other computer has one for.
pub fn of_unseen_pull(
    local: &[Project],
    projects_folder: &Path,
    list: &[ProjectSummary],
    theirs: ProjectId,
    info: &RemoteProject,
    peer: &str,
) -> Result<Vec<WritesTo>, String> {
    let mut projects = local.to_vec();
    let here = link::here_for(local, list, theirs);
    if let Some((mine, rid)) = link::to_match(local, here, list) {
        // Only when its projects changed between its two answers.
        if rid != theirs {
            return Err(format!(
                "{peer}'s projects changed while it was asked. Ask for the list again."
            ));
        }
        let l = Link::between(mine, rid, info);
        link::rekey(&mut projects, l.from, l.to, &l.folders)?;
    }
    check_names(info).map_err(|e| format!("{e:#}"))?;
    let placing = Placing {
        projects: &projects,
        project: theirs,
        info,
        projects_folder,
        home: None,
        peer,
    };
    // A folder the other computer has no place for is left out of a
    // pull, and so is one that can't be placed here.
    let there = info.folders.iter().filter(|rf| rf.path.is_some());
    let placed = there.filter_map(|rf| Some((rf, placing.of(rf).ok()?)));
    Ok(placed
        .map(|(rf, p)| WritesTo {
            name: p.known.map_or(&rf.name, |f| &f.name).clone(),
            path: p.path,
            new: p.new,
        })
        .collect())
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
