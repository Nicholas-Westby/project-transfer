//! What both computers held after their last transfer of a project, in
//! `baselines/<project id>/<computer id>.json`: one for each computer that
//! the project goes to.

use super::{Store, write_atomic};
use crate::model::{Baselines, InstanceId, ProjectId};
use anyhow::Context;
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};

impl Store {
    /// What this computer and `peer` held after the last transfer of
    /// `project` between the two, if this one started it.
    pub fn load_baselines(
        &self,
        project: ProjectId,
        peer: InstanceId,
    ) -> anyhow::Result<Option<Baselines>> {
        self.adopt_old(project);
        self.read_json(name(project, peer))
    }

    pub fn save_baselines(&self, project: ProjectId, b: &Baselines) -> anyhow::Result<()> {
        self.adopt_old(project);
        let path = self.root.join(name(project, b.peer));
        make_folder(&path)?;
        // Not pretty: it holds a number for every file in the project.
        let bytes = serde_json::to_vec(b)?;
        write_atomic(&path, &bytes).with_context(|| format!("could not write {}", path.display()))
    }

    /// For the transfer that `peer` started: that computer has the record
    /// from then on.
    pub fn remove_baselines_with(
        &self,
        project: ProjectId,
        peer: InstanceId,
    ) -> anyhow::Result<()> {
        self.adopt_old(project);
        let path = self.root.join(name(project, peer));
        gone(&path, std::fs::remove_file(&path))
    }

    /// For a project that is gone or has a new id: nothing would read them.
    pub fn remove_baselines(&self, project: ProjectId) -> anyhow::Result<()> {
        let old = self.root.join(old_name(project));
        gone(&old, std::fs::remove_file(&old))?;
        let all = self.root.join(folder(project));
        gone(&all, std::fs::remove_dir_all(&all))
    }

    /// An older version kept one for each project, of the last transfer that
    /// this computer started with whichever other one.
    fn adopt_old(&self, project: ProjectId) {
        let old = self.root.join(old_name(project));
        if !old.exists() {
            return;
        }
        let kept: Option<Baselines> = self.read_json(old_name(project)).ok().flatten();
        let kept = kept.filter(|b| self.is_of_the_last(project, b));
        let to = kept.map(|b| self.root.join(name(project, b.peer)));
        let moved = to.filter(|to| !to.exists() && make_folder(to).is_ok());
        let moved = moved.is_some_and(|to| std::fs::rename(&old, to).is_ok());
        if !moved {
            let _ = std::fs::remove_file(&old);
        }
    }

    /// Whether `b` is of the last transfer of `project`. The older version
    /// left it there when the other computer started one after it, and went
    /// by the time to pass over it.
    fn is_of_the_last(&self, project: ProjectId, b: &Baselines) -> bool {
        let all = self.load_projects().unwrap_or_default();
        let p = all.iter().find(|p| p.id == project);
        let last = p.and_then(|p| p.last_transfer.as_ref());
        last.is_some_and(|t| !t.by_peer && (t.peer, t.at_ms) == (b.peer, b.at_ms))
    }
}

fn make_folder(file: &Path) -> anyhow::Result<()> {
    let Some(dir) = file.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))
}

fn gone(path: &Path, removed: std::io::Result<()>) -> anyhow::Result<()> {
    match removed {
        Err(e) if e.kind() != NotFound => {
            Err(e).with_context(|| format!("could not remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn folder(project: ProjectId) -> PathBuf {
    Path::new("baselines").join(project.to_string())
}

fn name(project: ProjectId, peer: InstanceId) -> PathBuf {
    folder(project).join(format!("{peer}.json"))
}

fn old_name(project: ProjectId) -> PathBuf {
    Path::new("baselines").join(format!("{project}.json"))
}

#[cfg(test)]
#[path = "baselines_tests.rs"]
mod tests;
