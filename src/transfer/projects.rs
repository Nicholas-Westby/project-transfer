//! Project bookkeeping both sides of a transfer share: where a folder lands,
//! taking in a project from the other computer, and records.

use super::commands::wire_commands;
use super::validate_name;
use crate::model::{
    Baselines, Direction, Folder, FolderId, InstanceId, Project, ProjectId, TransferRecord,
};
use crate::net::Shared;
use anyhow::anyhow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tracing::warn;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Fails with a sentence for the preview when the computer that receives the
/// files could not hold a folder's name. The project's own name is a label;
/// `default_path` makes a folder name from it when it needs one.
pub fn check_names_for(
    folders: &[&str],
    dest: crate::model::Os,
    computer: &str,
) -> anyhow::Result<()> {
    let unusable = |kind: &str, name: &str| match dest {
        crate::model::Os::Windows => crate::naming::name_problem(kind, name),
        _ if validate_name(name).is_err() => {
            crate::naming::name_problem(kind, name).or_else(|| {
                Some(format!(
                    "{kind} name `{name}` can't be used as a folder name."
                ))
            })
        }
        _ => None,
    };
    for f in folders {
        if let Some(why) = unusable("Folder", f) {
            anyhow::bail!(
                "{why} {computer} can't hold it. Remove the folder from the project or rename \
                 it on disk, then preview again."
            );
        }
    }
    Ok(())
}

/// How many "<name> N" siblings to try before giving up.
const MAX_SUFFIX: u32 = 100;

/// Where a folder this computer has no path for lands:
/// `<projects>/<project>/<folder>` when the project has several folders,
/// otherwise `<projects>/<folder>`. Local names win over incoming ones.
///
/// The part directly under the Projects folder gets a " 2", " 3"... suffix
/// while the path equals, contains or lies inside another project's folder,
/// so a new folder never mirrors over someone else's files. `hint`, the
/// same place under home as on the other computer (see `home`), wins when
/// it is free by those rules and holds neither a disk top nor the Projects
/// folder. Every side uses this one function, so the preview shows the path
/// the transfer uses.
#[allow(clippy::too_many_arguments)] // One call per side; each must match.
pub fn default_path(
    projects_folder: &Path,
    all: &[Project],
    project: ProjectId,
    incoming_name: &str,
    folder: FolderId,
    folder_name: &str,
    incoming_multi: bool,
    hint: Option<&Path>,
) -> Result<PathBuf, String> {
    let local = all.iter().find(|p| p.id == project);
    let project_name = local.map_or(incoming_name, |p| p.name.as_str());
    let folder_name = local
        .and_then(|p| p.folders.iter().find(|f| f.id == folder))
        .map_or(folder_name, |f| f.name.as_str());
    let mut ids: HashSet<FolderId> = local
        .map(|p| p.folders.iter().map(|f| f.id).collect())
        .unwrap_or_default();
    ids.insert(folder);
    validate_name(folder_name)?;
    let multi = incoming_multi || ids.len() > 1;
    let holder = crate::naming::project_folder_name(project_name);
    let (top, rest) = if multi {
        (holder.as_str(), Some(folder_name))
    } else {
        (folder_name, None)
    };
    // The project's own other folders count too: a new folder must never
    // land inside one, or every push of that one would carry it along.
    let taken: Vec<(&str, &Path)> = all
        .iter()
        .flat_map(|p| {
            p.folders
                .iter()
                .filter(move |f| !(p.id == project && f.id == folder))
                .filter_map(move |f| Some((p.name.as_str(), f.local_path.as_deref()?)))
        })
        .collect();
    let free = |path: &Path| holder_of(all, project, folder, path).is_none();
    if let Some(h) = hint
        && h.parent().is_some()
        && !projects_folder.starts_with(h)
        && free(h)
    {
        return Ok(h.to_path_buf());
    }
    if let Some((name, path)) = taken.iter().find(|(_, t)| projects_folder.starts_with(t)) {
        return Err(format!(
            "The Projects folder {} is inside {}, a folder of project `{name}`. Choose another \
             Projects folder in Settings, then try again.",
            projects_folder.display(),
            path.display()
        ));
    }
    for n in 1..=MAX_SUFFIX {
        let mut path = match n {
            1 => projects_folder.join(top),
            n => projects_folder.join(format!("{top} {n}")),
        };
        if let Some(r) = rest {
            path.push(r);
        }
        if free(&path) {
            return Ok(path);
        }
    }
    Err(format!(
        "Could not find a free folder name for `{top}` in {}. Set this folder's path on this \
         computer, then try again.",
        projects_folder.display()
    ))
}

/// The project with a folder that `path` equals, holds or lies in, apart
/// from `folder` of `project` itself: a folder there would carry the other
/// along, or be carried, with every transfer.
fn holder_of<'a>(
    all: &'a [Project],
    project: ProjectId,
    folder: FolderId,
    path: &Path,
) -> Option<&'a str> {
    all.iter().find_map(|p| {
        let overlaps = p
            .folders
            .iter()
            .filter(|f| !(p.id == project && f.id == folder))
            .filter_map(|f| f.local_path.as_deref())
            .any(|t| path.starts_with(t) || t.starts_with(path));
        overlaps.then_some(p.name.as_str())
    })
}

/// Takes in `incoming` from the other computer: creates it if unknown, adds
/// folders it lacks, and gives each folder without a path `chosen[id]` or the
/// default, hinted by `hints[id]`. Never changes an existing path or a local
/// name.
pub fn adopt(
    projects: &mut Vec<Project>,
    incoming: &Project,
    projects_folder: &Path,
    chosen: &HashMap<FolderId, PathBuf>,
    hints: &HashMap<FolderId, PathBuf>,
) -> Result<(), String> {
    let multi = incoming.folders.len() > 1;
    let local = projects.iter().find(|p| p.id == incoming.id).cloned();
    let mut next = local.clone().unwrap_or_else(|| Project {
        id: incoming.id,
        name: incoming.name.clone(),
        folders: Vec::new(),
        primary: incoming.primary,
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    });
    next.description = next.description.newer(&incoming.description);
    for f in &incoming.folders {
        if !next.folders.iter().any(|x| x.id == f.id) {
            next.folders.push(Folder {
                id: f.id,
                name: f.name.clone(),
                local_path: None,
            });
        }
    }
    // Defaults are worked out against the project before this change, so a
    // preview of the same transfer shows the same paths.
    for f in next.folders.iter_mut().filter(|f| f.local_path.is_none()) {
        let path = match chosen.get(&f.id) {
            // A preview chose it against the list as it was then. A transfer
            // since, such as an earlier one in a batch, may have put a
            // folder there.
            Some(p) => match holder_of(projects, incoming.id, f.id, p) {
                Some(other) => {
                    return Err(format!(
                        "`{}` became part of project `{other}` after the preview. Preview \
                         again to give {} a folder of its own.",
                        p.display(),
                        f.name
                    ));
                }
                None => p.clone(),
            },
            None => default_path(
                projects_folder,
                projects,
                incoming.id,
                &incoming.name,
                f.id,
                &f.name,
                multi,
                hints.get(&f.id).map(PathBuf::as_path),
            )?,
        };
        f.local_path = Some(path);
    }
    if !next.folders.iter().any(|f| f.id == next.primary) {
        next.primary = next.folders[0].id;
    }
    match projects.iter_mut().find(|p| p.id == next.id) {
        Some(p) => *p = next,
        None => projects.push(next),
    }
    Ok(())
}

/// Changes the project list, saving it before memory changes so memory never
/// claims what the disk does not have.
pub async fn update_projects<T>(
    shared: &Shared,
    f: impl FnOnce(&mut Vec<Project>) -> Result<T, String>,
) -> anyhow::Result<T> {
    let mut guard = shared.projects.write().await;
    let mut next = guard.clone();
    let out = f(&mut next).map_err(|e| anyhow!(e))?;
    shared.store.save_projects(&next)?;
    *guard = next;
    Ok(out)
}

/// The project as sent to the other computer: no paths, no run hashes.
pub fn wire_project(p: &Project) -> Project {
    Project {
        folders: p
            .folders
            .iter()
            .map(|f| Folder {
                local_path: None,
                ..f.clone()
            })
            .collect(),
        commands: wire_commands(&p.commands),
        ..p.clone()
    }
}

/// Which computer started a transfer, so each side describes it from where
/// it sits.
pub enum StartedBy {
    /// This computer, which keeps what both computers hold now: each
    /// folder's baseline, for the next sync between them.
    Here(HashMap<FolderId, Vec<u64>>),
    Peer,
}

pub async fn record_transfer(
    shared: &Shared,
    project: ProjectId,
    peer: InstanceId,
    direction: Direction,
    files: u64,
    started: StartedBy,
) -> anyhow::Result<()> {
    let at_ms = now_ms();
    update_projects(shared, |all| {
        let p = all
            .iter_mut()
            .find(|p| p.id == project)
            .ok_or("The project is no longer on this computer.")?;
        p.last_transfer = Some(TransferRecord {
            at_ms,
            peer,
            direction,
            files,
            by_peer: matches!(started, StartedBy::Peer),
        });
        Ok(())
    })
    .await?;
    if let StartedBy::Here(folders) = started {
        let kept = Baselines {
            peer,
            at_ms,
            folders,
        };
        // The transfer went through either way; without this, the next
        // sync infers no removals.
        if let Err(e) = shared.store.save_baselines(project, &kept) {
            warn!("could not keep what both computers hold after the transfer: {e:#}");
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
