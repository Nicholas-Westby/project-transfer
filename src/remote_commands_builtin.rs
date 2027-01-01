//! The built-in transfers grant one direction for one project. Neither
//! runs a script. Only this computer's user can place its folders while
//! a grant is active (`net/handlers/folders.rs`). Environment is the one
//! that runs as any other command does.

use super::{allowed, runs_for_others};
use crate::chain::{BuiltIn, Task};
use crate::commands::command_hash;
use crate::model::{Command, CommandId, InstanceId, Os, Project, ProjectId, RemoteRuns};
use crate::protocol::RemoteCommand;

/// What `RemoteRuns::builtin` and `RemoteCommand::builtin` call it.
pub const COMPARE_PROJECT: &str = "compare_project";
pub const COMPARE_PROJECT_LABEL: &str = "Compare project";
pub const COMPARE_DESCRIPTION: &str = "Lists paths that differ between the two copies and checks the description. Each computer uses its own ignore rules. Nothing is copied or deleted.";
pub const TRANSFER_STATUS: &str = "transfer_status";
pub const TRANSFER_STATUS_LABEL: &str = "Transfer status";
pub const STATUS_DESCRIPTION: &str = "Checks whether the project differs and suggests a direction. It lists no files and copies nothing.";
pub const PUSH_FILES: &str = "push_files";
pub const PUSH_FILES_LABEL: &str = "Push files";
pub const PULL_FILES: &str = "pull_files";
pub const PULL_FILES_LABEL: &str = "Pull files";
pub const ENVIRONMENT: &str = "environment";
pub const ENVIRONMENT_LABEL: &str = "Environment";
pub const ENVIRONMENT_DESCRIPTION: &str = "Lists the system, processor, memory, volumes, shells and developer tools of the computer it runs on, with their versions. It changes nothing.";
/// What does the same in a terminal, as the app runs itself for it. It is
/// all that a version which doesn't know the command shows of it.
pub const ENVIRONMENT_LINE: &str = "project-transfer environment";

/// What a version that doesn't know built-in commands shows under it,
/// where it reads as a command to run. Read on the computer that asks.
pub(super) const FOR_AN_OLDER_VERSION: &str = "Copies this project's files from the computer \
    that keeps them to this one. Update Project Transfer on this computer to use it.";

pub(super) const PUSH_OLDER: &str =
    "Copies this project's files to this computer. Update Project Transfer to use it.";

/// Ignore the fallback instructions sent to peers that predate file commands.
pub fn file_description(c: &RemoteCommand) -> Option<&str> {
    match c.description.as_str() {
        "" | FOR_AN_OLDER_VERSION | PUSH_OLDER => None,
        text => Some(text),
    }
}

/// Which built-in command `c` is, if this computer keeps it as one.
pub fn builtin(c: &Command) -> Option<&str> {
    c.remote.as_ref()?.builtin.as_deref()
}

/// Whether `c` is Environment, which this app's own program runs: it has
/// output, a history and a Stop as a command with a script does.
pub fn runs_app(c: &Command) -> bool {
    builtin(c) == Some(ENVIRONMENT)
}

/// Store a local shortcut as a built-in with no grants, so transfers omit it.
pub fn configuration(op: crate::backup::Operation, now_ms: i64) -> Command {
    let mut c = built_in_command(&[], now_ms, &op.label().to_ascii_lowercase(), op.label());
    c.description = op.description().into();
    c
}

/// A new Pull files command for `computers`.
pub fn pull_files(computers: &[InstanceId], now_ms: i64) -> Command {
    built_in_command(computers, now_ms, PULL_FILES, PULL_FILES_LABEL)
}

pub fn push_files(computers: &[InstanceId], now_ms: i64) -> Command {
    built_in_command(computers, now_ms, PUSH_FILES, PUSH_FILES_LABEL)
}

pub fn compare_project(computers: &[InstanceId], now_ms: i64) -> Command {
    built_in_command(computers, now_ms, COMPARE_PROJECT, COMPARE_PROJECT_LABEL)
}

pub fn transfer_status(computers: &[InstanceId], now_ms: i64) -> Command {
    built_in_command(computers, now_ms, TRANSFER_STATUS, TRANSFER_STATUS_LABEL)
}

pub fn environment(computers: &[InstanceId], now_ms: i64) -> Command {
    built_in_command(computers, now_ms, ENVIRONMENT, ENVIRONMENT_LABEL)
}

/// What a built-in step of a chain (`chain::BuiltIn`) runs as. No project
/// has it.
pub(crate) fn for_a_step(kind: &str, label: &str) -> Command {
    built_in_command(&[], 0, kind, label)
}

pub(super) fn built_in_command(
    computers: &[InstanceId],
    now_ms: i64,
    kind: &str,
    label: &str,
) -> Command {
    let mut ticked: Vec<InstanceId> = Vec::new();
    for id in computers {
        if !ticked.contains(id) {
            ticked.push(*id);
        }
    }
    let mut c = Command {
        id: CommandId::new_v4(),
        label: label.into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: now_ms,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    c.remote = Some(RemoteRuns {
        local: Default::default(),
        gated: false,
        computers: ticked,
        allowed_hash: command_hash(&c),
        builtin: Some(kind.into()),
        texts: Vec::new(),
        with: None,
        stops_after: None,
    });
    c
}

/// Whether `computer` may copy the files of `project` from this computer
/// because its user ticked it for that project's Pull files.
pub fn may_pull(projects: &[Project], project: ProjectId, computer: InstanceId) -> bool {
    let p = projects.iter().find(|p| p.id == project);
    p.is_some_and(|p| {
        let mut all = p.commands.iter();
        all.any(|c| builtin(c) == Some(PULL_FILES) && allowed(projects, p, c, computer))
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

pub fn may_push(projects: &[Project], project: ProjectId, computer: InstanceId) -> bool {
    projects.iter().find(|p| p.id == project).is_some_and(|p| {
        p.commands
            .iter()
            .any(|c| builtin(c) == Some(PUSH_FILES) && allowed(projects, p, c, computer))
    })
}

/// Whether `computer` can have what `b`, a step of a chain of `p`, does
/// done here without that chain. What this computer pushes to it, it can
/// pull from here, and the other way round.
pub fn allowed_step(all: &[Project], p: &Project, b: &BuiltIn, computer: InstanceId) -> bool {
    let granted = |kinds: &[&str]| {
        let mut commands = p.commands.iter();
        commands
            .any(|c| builtin(c).is_some_and(|k| kinds.contains(&k)) && allowed(all, p, c, computer))
    };
    let own = b.with.as_ref().is_none_or(|w| w.id == computer);
    own && match b.task {
        Task::PushFiles => granted(&[PULL_FILES]),
        Task::PullFiles => granted(&[PUSH_FILES]),
        Task::CompareProject => granted(&[COMPARE_PROJECT]),
        Task::TransferStatus => granted(&[TRANSFER_STATUS, COMPARE_PROJECT]),
        Task::Environment => granted(&[ENVIRONMENT]),
        Task::Backup | Task::Unknown => false,
    }
}

pub fn push_offers(offered: &[RemoteCommand]) -> Vec<ProjectId> {
    offered
        .iter()
        .filter(|c| c.builtin.as_deref() == Some(PUSH_FILES))
        .map(|c| c.project)
        .collect()
}

pub fn pushed_by_others(p: &Project) -> bool {
    p.commands
        .iter()
        .any(|c| builtin(c) == Some(PUSH_FILES) && runs_for_others(c))
}
