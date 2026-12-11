//! The folders a look goes through: every folder either computer's copy
//! of the project has, paired up by id.

use crate::model::{FolderId, Project};
use crate::protocol::RemoteProject;
use std::path::PathBuf;

/// One folder of the project, as either computer has it.
pub(super) struct Both {
    pub(super) id: FolderId,
    pub(super) name: String,
    pub(super) project_name: String,
    pub(super) multi: bool,
    /// Where it is on this computer, when it is set up and there.
    pub(super) here: Option<PathBuf>,
    /// Where it was set up on this computer, when nothing is there now.
    pub(super) missing: Option<PathBuf>,
    /// Whether the other computer's project has it.
    pub(super) there: bool,
}

/// Every folder either computer's project has: this computer's first, in
/// its order, then the other computer's.
pub(super) fn folders(local: Option<&Project>, info: Option<&RemoteProject>) -> Vec<Both> {
    let mut out: Vec<Both> = Vec::new();
    let in_info = |id: FolderId| info.is_some_and(|i| i.folders.iter().any(|f| f.id == id));
    if let Some(p) = local {
        for f in &p.folders {
            out.push(Both {
                id: f.id,
                name: f.name.clone(),
                project_name: p.name.clone(),
                multi: p.folders.len() > 1,
                here: f.local_path.clone().filter(|r| r.is_dir()),
                missing: f.local_path.clone().filter(|r| !r.is_dir()),
                there: in_info(f.id),
            });
        }
    }
    if let Some(i) = info {
        for f in &i.folders {
            if !out.iter().any(|b| b.id == f.id) {
                out.push(Both {
                    id: f.id,
                    name: f.name.clone(),
                    project_name: i.name.clone(),
                    multi: i.folders.len() > 1,
                    here: None,
                    missing: None,
                    there: true,
                });
            }
        }
    }
    out
}
