//! Editing projects and their folders. Every edit keeps the primary folder a
//! member of the project and never touches files on disk.

mod proposal;
use super::Core;
use crate::chain;
use crate::model::{Description, Folder, FolderId, Project, ProjectId};
use crate::transfer::home;
use crate::transfer::projects::{now_ms, update_projects};
use std::path::{Path, PathBuf};

pub(super) type Edit<T> = Result<T, String>;

impl Core {
    /// Applies `f`, saves, refreshes the UI and records `f`'s sentence.
    async fn edit(&self, f: impl FnOnce(&mut Vec<Project>) -> Edit<String>) -> anyhow::Result<()> {
        let text = update_projects(&self.shared, f).await?;
        self.sync_projects().await;
        self.ui.info(text);
        Ok(())
    }

    /// Shows the projects and the shared commands as they are now.
    pub(super) async fn sync_projects(&self) {
        let projects = self.shared.projects.read().await.clone();
        let library = self.shared.shared_commands.read().await.clone();
        self.ui.update(|s| {
            s.projects = projects;
            s.shared_commands = library;
        });
        self.look_again();
    }

    pub(super) async fn create_project(&self, name: String, folder: PathBuf) -> anyhow::Result<()> {
        self.edit(|all| {
            let name = project_name(&name)?;
            check_folder(all, &folder, None, None)?;
            let f = Folder {
                id: FolderId::new_v4(),
                name: usable_folder_name(&folder)?,
                local_path: Some(folder.clone()),
            };
            all.push(Project {
                id: ProjectId::new_v4(),
                name: name.clone(),
                primary: f.id,
                folders: vec![f],
                commands: Vec::new(),
                last_transfer: None,
                description: Default::default(),
            });
            Ok(format!(
                "Created project `{name}` with folder {}.",
                folder.display()
            ))
        })
        .await
    }

    pub(super) async fn rename_project(&self, id: ProjectId, name: String) -> anyhow::Result<()> {
        self.edit(|all| {
            let name = project_name(&name)?;
            let p = project(all, id)?;
            let old = std::mem::replace(&mut p.name, name.clone());
            Ok(format!("Renamed project `{old}` to `{name}`."))
        })
        .await
    }

    pub(super) async fn set_description(&self, id: ProjectId, text: String) -> anyhow::Result<()> {
        // Trailing blank lines are a slip of the Enter key, not content.
        let text = text.trim_end().to_string();
        self.edit(|all| {
            let p = project(all, id)?;
            p.description = Description::edited(&text, &p.description, now_ms());
            Ok(format!("Saved the description of `{}`.", p.name))
        })
        .await
    }

    pub(super) async fn delete_project(&self, id: ProjectId) -> anyhow::Result<()> {
        let mut chains = Vec::new();
        self.edit(|all| {
            let p = project(all, id)?;
            let name = p.name.clone();
            chains.extend(
                p.commands
                    .iter()
                    .filter(|c| c.chain.is_some())
                    .map(|c| c.id),
            );
            all.retain(|p| p.id != id);
            chain::forget_gone(all);
            Ok(format!(
                "Removed project `{name}` from this computer. Its files are still on disk."
            ))
        })
        .await?;
        for cmd in chains {
            self.runs.stop(cmd);
        }
        // What it and other computers held after its transfers; nothing
        // reads it now.
        if let Err(e) = self.shared.store.remove_baselines(id) {
            tracing::warn!("{e:#}");
        }
        // A project pulled back later under the same id starts unstarred.
        let has_settings = {
            let s = self.shared.settings.read().await;
            s.watch.starred.contains(&id)
                || s.command_order.contains_key(&id)
                || s.project_groups.of(id).is_some()
                || s.project_ignores.contains_key(&id)
        };
        if has_settings {
            self.update_settings(|s| {
                s.command_order.remove(&id);
                s.project_groups.take(&[id]);
                s.project_ignores.remove(&id);
                s.watch.starred.retain(|p| *p != id);
            })
            .await?;
        }
        self.ui.update(|s| {
            s.changes.checked.remove(&id);
        });
        Ok(())
    }

    pub(super) async fn add_folder(&self, id: ProjectId, path: PathBuf) -> anyhow::Result<()> {
        self.edit(|all| {
            check_folder(all, &path, Some(id), None)?;
            let p = project(all, id)?;
            let name = proposal::add(p, &path)?;
            Ok(format!(
                "Added folder `{name}` ({}) to `{}`.",
                path.display(),
                p.name
            ))
        })
        .await
    }

    pub(super) async fn remove_folder(
        &self,
        id: ProjectId,
        folder: FolderId,
    ) -> anyhow::Result<()> {
        self.edit(|all| {
            let p = project(all, id)?;
            let at = p
                .folders
                .iter()
                .position(|f| f.id == folder)
                .ok_or(GONE_FOLDER)?;
            if p.folders.len() == 1 {
                return Err(format!(
                    "`{}` needs at least one folder. Delete the project instead.",
                    p.name
                ));
            }
            let removed = p.folders.remove(at);
            if p.primary == folder {
                p.primary = p.folders[at.min(p.folders.len() - 1)].id;
            }
            Ok(format!(
                "Removed folder `{}` from `{}`. Its files are still on disk.",
                removed.name, p.name
            ))
        })
        .await
    }

    pub(super) async fn set_folder_path(
        &self,
        id: ProjectId,
        folder: FolderId,
        path: PathBuf,
    ) -> anyhow::Result<()> {
        self.edit(|all| {
            check_folder(all, &path, Some(id), Some(folder))?;
            let p = project(all, id)?;
            let f = p
                .folders
                .iter_mut()
                .find(|f| f.id == folder)
                .ok_or(GONE_FOLDER)?;
            f.local_path = Some(path.clone());
            Ok(format!(
                "Folder `{}` of `{}` is now {} on this computer.",
                f.name,
                p.name,
                path.display()
            ))
        })
        .await
    }

    pub(super) async fn set_primary(&self, id: ProjectId, folder: FolderId) -> anyhow::Result<()> {
        self.edit(|all| {
            let p = project(all, id)?;
            let f = p
                .folders
                .iter()
                .find(|f| f.id == folder)
                .ok_or(GONE_FOLDER)?;
            let text = format!(
                "`{}` is now the primary folder of `{}`. Commands run there.",
                f.name, p.name
            );
            p.primary = folder;
            Ok(text)
        })
        .await
    }
}

const GONE_PROJECT: &str = "That project is no longer on this computer.";
const GONE_FOLDER: &str = "That folder is no longer part of the project.";

pub(super) fn project(all: &mut [Project], id: ProjectId) -> Edit<&mut Project> {
    let at = position(all, id)?;
    Ok(&mut all[at])
}

/// Where the project is among `all`, for an edit that looks at the others
/// as well.
pub(super) fn position(all: &[Project], id: ProjectId) -> Edit<usize> {
    let at = all.iter().position(|p| p.id == id);
    at.ok_or_else(|| GONE_PROJECT.to_string())
}

pub(super) fn required(text: &str, why: &str) -> Edit<String> {
    let t = text.trim();
    if t.is_empty() {
        return Err(why.to_string());
    }
    Ok(t.to_string())
}

/// A project's name is a label: anything but blank, and no longer than
/// other computers keep of it. Where one needs a folder named after it,
/// `naming::project_folder_name` makes one.
pub(crate) fn project_name(text: &str) -> Edit<String> {
    let name = required(text, "Enter a name for the project.")?;
    match crate::proposals::long_label(&name) {
        Some(why) => Err(why),
        None => Ok(name),
    }
}

fn usable_folder_name(path: &Path) -> Edit<String> {
    let name = folder_name(path);
    match crate::naming::name_problem("Folder", &name) {
        Some(why) => Err(format!(
            "{why} Rename the folder on disk or choose another one."
        )),
        None => Ok(name),
    }
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "folder".to_string())
}

/// Only a local choice can share a folder between projects.
fn check_folder(
    all: &[Project],
    path: &Path,
    project: Option<ProjectId>,
    except: Option<FolderId>,
) -> Edit<()> {
    if !path.is_dir() {
        return Err(format!(
            "{} is not a folder on this computer. Choose another folder.",
            path.display()
        ));
    }
    fits(all, path, project, except)
}

fn fits(
    all: &[Project],
    path: &Path,
    project: Option<ProjectId>,
    except: Option<FolderId>,
) -> Edit<()> {
    if let Some(why) = home::too_broad(path, home::real_home().as_deref()) {
        return Err(why);
    }
    home::check_overlap(all, path, project, except, true)
}

/// Why `path`, which this computer's user just chose, can't be a folder of
/// `project`, for a sheet to say at once. Saving it looks at it again.
pub fn folder_problem(all: &[Project], path: &Path, project: ProjectId) -> Option<String> {
    let fits = || fits(all, path, Some(project), None);
    usable_folder_name(path).and_then(|_| fits()).err()
}
