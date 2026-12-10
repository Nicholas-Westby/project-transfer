//! The remote command that is built in: Pull files. It runs nothing. The
//! computers ticked for it may copy its project's files from this
//! computer, as a pull does, whatever else they may do here: a computer
//! that may not pull otherwise gets this one project and no other.
//!
//! What they read is the folders this computer's user set up for the
//! project. So that it stays those, no other computer adds a folder to
//! such a project or moves one (`net/handlers/folders.rs`).

use super::{allowed, runs_for_others};
use crate::commands::command_hash;
use crate::model::{Command, CommandId, InstanceId, Os, Project, ProjectId, RemoteRuns};
use crate::protocol::RemoteCommand;

/// What `RemoteRuns::builtin` and `RemoteCommand::builtin` call it.
pub const PULL_FILES: &str = "pull_files";
pub const PULL_FILES_LABEL: &str = "Pull files";

/// What a version that doesn't know built-in commands shows under it,
/// where it reads as a command to run. Read on the computer that asks.
pub(super) const FOR_AN_OLDER_VERSION: &str = "Copies this project's files from the computer \
    that keeps them to this one. Update Project Transfer on this computer to use it.";

/// Which built-in command `c` is, if this computer keeps it as one.
pub fn builtin(c: &Command) -> Option<&str> {
    c.remote.as_ref()?.builtin.as_deref()
}

/// A new Pull files command for `computers`.
pub fn pull_files(computers: &[InstanceId], now_ms: i64) -> Command {
    let mut ticked: Vec<InstanceId> = Vec::new();
    for id in computers {
        if !ticked.contains(id) {
            ticked.push(*id);
        }
    }
    let mut c = Command {
        id: CommandId::new_v4(),
        label: PULL_FILES_LABEL.into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: now_ms,
        deleted: false,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    c.remote = Some(RemoteRuns {
        computers: ticked,
        allowed_hash: command_hash(&c),
        builtin: Some(PULL_FILES.into()),
    });
    c
}

/// Whether `computer` may copy the files of `project` from this computer
/// because its user ticked it for that project's Pull files.
pub fn may_pull(projects: &[Project], project: ProjectId, computer: InstanceId) -> bool {
    let p = projects.iter().find(|p| p.id == project);
    p.is_some_and(|p| {
        let mut all = p.commands.iter();
        all.any(|c| builtin(c) == Some(PULL_FILES) && allowed(c, computer))
    })
}

/// On the computer that asks: the projects among what another computer
/// offers whose files it lets this one pull.
pub fn pull_offers(offered: &[RemoteCommand]) -> Vec<ProjectId> {
    let pulls = |c: &&RemoteCommand| c.builtin.as_deref() == Some(PULL_FILES);
    offered.iter().filter(pulls).map(|c| c.project).collect()
}

/// Whether some paired computer may copy `p`'s files that way.
pub fn pulled_by_others(p: &Project) -> bool {
    let mut all = p.commands.iter();
    all.any(|c| builtin(c) == Some(PULL_FILES) && runs_for_others(c))
}
