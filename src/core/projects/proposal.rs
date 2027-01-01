//! Accepting a proposed project, or changes to one. The folder is the one
//! this computer's user chose: a proposal can't name any.

use super::{
    Core, Description, Edit, Folder, FolderId, Project, check_folder, now_ms, project,
    project_name, usable_folder_name,
};
use crate::proposals::{Item, State, What};
use std::path::Path;

pub(super) fn add(p: &mut Project, path: &Path) -> Edit<String> {
    let base = usable_folder_name(path)?;
    let mut name = base.clone();
    for n in 2.. {
        if !p.folders.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
            break;
        }
        name = format!("{base} {n}");
    }
    p.folders.push(Folder {
        id: FolderId::new_v4(),
        name: name.clone(),
        local_path: Some(path.to_owned()),
    });
    Ok(name)
}

/// Adds the project, and says so.
fn create(
    all: &mut Vec<Project>,
    item: &Item,
    name: String,
    folder: Option<&Path>,
) -> Edit<String> {
    let path = folder.ok_or("Choose the project's folder on this computer.")?;
    let f = Folder {
        id: FolderId::new_v4(),
        name: usable_folder_name(path)?,
        local_path: Some(path.to_owned()),
    };
    let did = format!("Created project `{name}` with folder {}", path.display());
    all.push(Project {
        id: item.project,
        name,
        primary: f.id,
        folders: vec![f],
        commands: Vec::new(),
        description: Default::default(),
        last_transfer: None,
    });
    Ok(did)
}

/// Gives `p` a new name and one more folder, where there is one, and says
/// what changed.
fn change(p: &mut Project, name: Option<String>, folder: Option<&Path>) -> Edit<String> {
    let old = match name {
        Some(name) => std::mem::replace(&mut p.name, name),
        None => p.name.clone(),
    };
    let added = match folder {
        Some(path) => format!(" and added folder `{}` ({})", add(p, path)?, path.display()),
        None => String::new(),
    };
    Ok(match old == p.name {
        true => format!("Changed project `{old}`{added}"),
        false => format!("Renamed project `{old}` to `{}`{added}", p.name),
    })
}

impl Core {
    /// Saves what accepting `item`, which the computer called `from`
    /// proposed, makes, in the folder its user chose where it needs one.
    pub(in crate::core) async fn accept_project(
        &self,
        from: &str,
        item: &Item,
        shown: &str,
        folder: Option<&Path>,
    ) -> Edit<State> {
        let What::Project(edit) = &item.what else {
            return Err("This is not a project proposal.".into());
        };
        self.edit(|all| {
            if edit.review(item, all, folder)? != shown {
                return Err(super::super::proposed_decide::CHANGED.into());
            }
            if let Some(path) = folder {
                check_folder(all, path, Some(item.project), None)?;
            }
            let name = edit.name.as_deref().map(project_name).transpose()?;
            let did = match edit.create {
                true => create(all, item, name.unwrap_or_default(), folder)?,
                false => change(project(all, item.project)?, name, folder)?,
            };
            let p = project(all, item.project)?;
            let text = edit.description.as_ref();
            // One it has already keeps its time: the newest one is sent on.
            if let Some(text) = text.filter(|t| **t != p.description.text) {
                p.description = Description::edited(text, &p.description, now_ms());
            }
            Ok(format!("{did}, as {from} proposed."))
        })
        .await
        .map_err(|e| format!("{e:#}"))?;
        Ok(State::Applied)
    }
}
