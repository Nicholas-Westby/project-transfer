//! Whose word it is where a project's folders are on this computer. A
//! computer that may push adds folders to a project and says where one
//! should be (`SyncProject`, `BeginPush`, `SetFolderPath`), until this
//! computer's user gives a paired computer something that goes by those
//! folders: a command to run in the primary one, by itself or in a chain of
//! any project, or the files to pull (`remote_commands`). From then on only
//! that user places them, or a computer that may push could have another
//! read, or run commands in, a folder of its choosing.

use crate::model::{Folder, Os, Project};
use crate::protocol::FolderScan;
use crate::remote_commands::{pulled_by_others, pushed_by_others, run_by_others};

/// Why another computer can't move `folder` of `p`, one of `all`, if it
/// can't. `me` is this computer's name: the asker shows the words.
pub(super) fn kept_in_place(
    all: &[Project],
    p: &Project,
    folder: &Folder,
    me: &str,
) -> Option<String> {
    let name = &p.name;
    if pushed_by_others(p) {
        return Some(format!(
            "{me} lets computers push files to `{name}`. Only its user can move its folders. Change it on {me}."
        ));
    }
    if pulled_by_others(p) {
        return Some(format!(
            "{me} lets other computers pull the files of `{name}`, so only its user can move \
             its folders. Change it on {me}."
        ));
    }
    // Commands other computers run here run in the primary folder. Moved
    // by one of them, they would read, and run, the files of a folder it
    // chose.
    (p.primary == folder.id && run_by_others(all, p)).then(|| {
        format!(
            "{me} runs commands of `{name}` for other computers in `{}`, so only its user can \
             move that folder. Change it on {me}.",
            folder.name
        )
    })
}

/// Why `incoming` can't be taken in from another computer as it is: doing
/// so would give a folder a place, which here goes by names and a hint
/// that computer sends. A project new to this computer is all its own.
pub(super) fn placed_here_only(all: &[Project], incoming: &Project, me: &str) -> Option<String> {
    let local = all.iter().find(|p| p.id == incoming.id)?;
    let known = |f: &&Folder| local.folders.iter().any(|x| x.id == f.id);
    let unplaced = |f: &&Folder| f.local_path.is_none();
    let name = &local.name;
    if pushed_by_others(local)
        && (incoming.folders.iter().any(|f| !known(&f))
            || local.folders.iter().any(|f| unplaced(&f)))
    {
        return Some(format!(
            "{me} lets computers push files to `{name}`. Only its user can add or place folders. Set them up on {me}."
        ));
    }
    if pulled_by_others(local) {
        let added = incoming.folders.iter().any(|f| !known(&f));
        let anything = added || local.folders.iter().any(|f| unplaced(&f));
        return anything.then(|| {
            format!(
                "{me} lets other computers pull the files of `{name}`, so only its user can \
                 add a folder to it or choose where one is. Do that on {me}, then try again."
            )
        });
    }
    let primary = local.folders.iter().find(|f| f.id == local.primary)?;
    (unplaced(&primary) && run_by_others(all, local)).then(|| {
        format!(
            "{me} runs commands of `{name}` for other computers in `{}`, which has no place \
             there yet, so only its user can choose one. Choose it on {me}, then try again.",
            primary.name
        )
    })
}

/// A folder this computer has no place for, with nothing said of where
/// one might be: what a computer that only pulls files is told of it.
pub(super) fn not_set_up() -> FolderScan {
    FolderScan {
        manifest: Default::default(),
        path: String::new(),
        exists: false,
        set_up: false,
        os: Os::current(),
        baseline: None,
        baseline_at: None,
    }
}

#[cfg(test)]
#[path = "folders_tests.rs"]
mod tests;
