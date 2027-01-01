//! Remote commands: a command this computer runs for the paired computers
//! its user ticked. Those computers see it, run it here and read what it
//! prints, whatever they may push or pull. Grants stay here. A public
//! shared script can change during library exchange, but a new script or
//! new input types cannot run remotely without review on this computer.
//! A chain of commands goes by the same rules (`chain`), with a hash of
//! each of its commands' texts, of whichever project they are.
//!
//! The text is all that is fixed. A computer that may push changes the
//! files a command reads or runs, so the window says what ticking such a
//! computer means (`ui/remote_box.rs`), and none can move the folder a
//! command runs in (`net/handlers/details.rs`).

use crate::chain;
use crate::commands::command_hash;
use crate::model::{Command, CommandId, InstanceId, Os, Project, ProjectId, RemoteRuns};
use crate::protocol::RemoteCommand;
use crate::shared_commands::stamp_after;

#[path = "remote_commands_between.rs"]
mod between;
#[path = "remote_commands_builtin.rs"]
mod built_in;
#[path = "remote_commands_continuous.rs"]
mod continuous;
#[path = "remote_commands_hidden.rs"]
mod hidden;
use crate::model::FolderId;
pub use between::{Between, anyway, may_anyway};
pub(crate) use built_in::for_a_step;
pub use built_in::{
    COMPARE_DESCRIPTION, COMPARE_PROJECT, COMPARE_PROJECT_LABEL, ENVIRONMENT,
    ENVIRONMENT_DESCRIPTION, ENVIRONMENT_LABEL, ENVIRONMENT_LINE, PULL_FILES, PULL_FILES_LABEL,
    PUSH_FILES, PUSH_FILES_LABEL, STATUS_DESCRIPTION, TRANSFER_STATUS, TRANSFER_STATUS_LABEL,
    allowed_step, builtin, compare_project, configuration, environment, file_description, may_pull,
    may_push, pull_files, pull_offers, pulled_by_others, push_files, push_offers, pushed_by_others,
    runs_app, transfer_status,
};
pub use continuous::{
    CONTINUOUS_PULL, CONTINUOUS_PULL_LABEL, CONTINUOUS_PUSH, CONTINUOUS_PUSH_LABEL, Continuous,
    Stops, label as continuous_label, only_here, quiet_time,
};
pub use hidden::HIDDEN;
pub(crate) use hidden::{public_line, stands_in};

/// The longest value taken for one input. Values become environment
/// variables, which every system limits in size.
pub const MAX_INPUT_BYTES: usize = 16 * 1024;

/// Whether `c` stays on this computer. A chain always does, as it means
/// nothing without this project's commands, and a remote command does
/// until its user lets it travel again.
pub fn kept_here(c: &Command) -> bool {
    c.chain.is_some() || c.remote.is_some()
}

pub fn gated(c: &Command) -> bool {
    c.remote.as_ref().is_some_and(|r| r.gated)
}

/// Whether `c` is some paired computer's to run here, paused or not.
pub fn runs_for_others(c: &Command) -> bool {
    !c.deleted && c.remote.as_ref().is_some_and(|r| !r.computers.is_empty())
}

/// Why only this computer's user says where `folder` of `p` is, if that
/// is so: what other computers do there, to end a sentence with. A place
/// another computer names, as it does for a folder it sends or hints at
/// for one it is asked about, could be any folder under home. A chain of
/// any project in `all` can have commands of `p` run for them.
pub fn placed_by_user(all: &[Project], p: &Project, folder: FolderId) -> Option<&'static str> {
    if pushed_by_others(p) {
        return Some("other computers push files to this project");
    }
    if pulled_by_others(p) {
        return Some("other computers pull this project's files from this computer");
    }
    if p.commands
        .iter()
        .any(|c| builtin(c) == Some(COMPARE_PROJECT) && runs_for_others(c))
    {
        return Some("other computers compare this project's files");
    }
    if p.commands
        .iter()
        .any(|c| builtin(c) == Some(TRANSFER_STATUS) && runs_for_others(c))
    {
        return Some("other computers check this project's transfer status");
    }
    if chain::copied_for_others(p) {
        return Some("other computers run a chain that copies or compares its files");
    }
    let runs = p.primary == folder && run_by_others(all, p);
    runs.then_some("other computers run this project's commands in it")
}

/// Whether other computers may have a command of `p` run in its primary
/// folder, by itself or in a chain of any project in `all`.
pub fn run_by_others(all: &[Project], p: &Project) -> bool {
    p.commands.iter().any(runs_for_others) || chain::others_run_in(all, p.id)
}

/// Whether `computer` may run `c`, a command of `p`, here. A chain can have
/// commands of the other projects in `all`.
pub fn allowed(all: &[Project], p: &Project, c: &Command, computer: InstanceId) -> bool {
    !only_here(c) && ticked(c, computer) && !paused(all, p, c)
}

/// Whether this computer's user lets `computer` run `c`, be it paused
/// for now or not. A run under way goes on only while this holds.
pub fn ticked(c: &Command, computer: InstanceId) -> bool {
    !c.deleted
        && c.remote
            .as_ref()
            .is_some_and(|r| r.computers.contains(&computer))
}

/// Input types are part of the reviewed text of a shared command. Only
/// unlinked commands can rely on the older, script-only hash.
fn approved_hash(c: &Command) -> String {
    if c.linked_to.is_some() {
        chain::text_hash(&c.line, &c.input_types)
    } else {
        command_hash(c)
    }
}

pub fn paused(all: &[Project], p: &Project, c: &Command) -> bool {
    let Some(r) = &c.remote else { return false };
    match &c.chain {
        Some(steps) => chain::paused(all, p, steps, r),
        None => {
            r.allowed_hash != approved_hash(c)
                && (c.linked_to.is_some()
                    || r.allowed_hash != chain::text_hash(&c.line, &c.input_types))
        }
    }
}

/// What `computer` may run here, in the order of the projects.
pub fn offered(projects: &[Project], computer: InstanceId) -> Vec<RemoteCommand> {
    let mut list = Vec::new();
    for p in projects {
        let mine = |c: &&Command| allowed(projects, p, c, computer);
        for c in p.commands.iter().filter(mine) {
            let description =
                match builtin(c) {
                    None => c.description.clone(),
                    Some(COMPARE_PROJECT) if c.description.is_empty() => COMPARE_DESCRIPTION.into(),
                    Some(TRANSFER_STATUS) if c.description.is_empty() => STATUS_DESCRIPTION.into(),
                    Some(ENVIRONMENT) if c.description.is_empty() => ENVIRONMENT_DESCRIPTION.into(),
                    Some(
                        PUSH_FILES | PULL_FILES | TRANSFER_STATUS | COMPARE_PROJECT | ENVIRONMENT,
                    ) if !c.description.is_empty() => c.description.clone(),
                    Some(PUSH_FILES) => built_in::PUSH_OLDER.into(),
                    Some(PULL_FILES) => built_in::FOR_AN_OLDER_VERSION.to_string(),
                    // One a newer version wrote, which this one can't do.
                    Some(_) => continue,
                };
            let (runs, kind) = (runs_app(c), builtin(c).map(String::from));
            list.push(RemoteCommand {
                gated: gated(c),
                project: p.id,
                project_name: p.name.clone(),
                id: c.id,
                label: c.label.clone(),
                line: match runs {
                    true => ENVIRONMENT_LINE.into(),
                    false => public_line(c),
                },
                description,
                input_types: c.input_types.clone(),
                os: Os::current(),
                builtin: kind.clone().filter(|_| !runs),
                app: kind.filter(|_| runs),
                chain: c
                    .chain
                    .as_ref()
                    .and_then(|steps| steps.remote_outline(projects, p).ok()),
            });
        }
    }
    list
}

/// The command `computer` asks for, if it is one it may run here. Whoever
/// asks, a run goes through this, at the moment it starts.
pub fn to_run(
    projects: &[Project],
    project: ProjectId,
    command: CommandId,
    computer: InstanceId,
) -> Option<(&Project, &Command)> {
    let p = projects.iter().find(|p| p.id == project)?;
    let c = p.commands.iter().find(|c| c.id == command)?;
    allowed(projects, p, c, computer).then_some((p, c))
}

/// This computer's user changed `c`'s text: that text is what the
/// computers they ticked run from now on.
pub fn edited_here(c: &mut Command) {
    let hash = approved_hash(c);
    if let Some(r) = &mut c.remote {
        r.allowed_hash = hash;
    }
}

/// Keep host settings even on a command nobody else can run.
pub(crate) fn configure(c: &mut Command, local: crate::command_text::Local) {
    if !local.empty() {
        keep(c);
    }
    if let Some(r) = &mut c.remote {
        r.local = local;
    }
}

pub(crate) fn keep(c: &mut Command) {
    if c.remote.is_none() {
        c.remote = Some(RemoteRuns {
            local: Default::default(),
            gated: false,
            computers: vec![],
            allowed_hash: approved_hash(c),
            builtin: None,
            texts: vec![],
            with: None,
            stops_after: None,
        });
    }
}

/// Lets `computers`, and no others, run `c` here with the text it has now.
/// From the first of them on it stays on this computer, and still does
/// once none is left: its text may be there to stay, so only `let_travel`
/// sends it out again. Starting to keep it is stamped as an edit: its
/// deletion has to win over the copies other computers hold.
pub fn allow(c: &mut Command, computers: &[InstanceId], now_ms: i64) {
    if only_here(c) {
        return;
    }
    let mut ticked: Vec<InstanceId> = Vec::new();
    for id in computers {
        if !ticked.contains(id) {
            ticked.push(*id);
        }
    }
    let was_kept = kept_here(c);
    if ticked.is_empty() && !was_kept {
        return;
    }
    c.remote = Some(RemoteRuns {
        local: c.local(),
        gated: gated(c),
        computers: ticked,
        allowed_hash: approved_hash(c),
        // Who it is for changes; what it is doesn't.
        builtin: builtin(c).map(String::from),
        texts: Vec::new(),
        with: None,
        stops_after: None,
    });
    if !was_kept && c.linked_to.is_none() {
        c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms);
    }
}

/// Lets `c` travel with its project again, for no computer to run here.
/// Stamped as an edit, so that it wins over its deletion elsewhere.
pub fn let_travel(c: &mut Command, now_ms: i64) {
    if c.remote.take().is_some() {
        c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms);
    }
}

/// Takes `computer` off every command, as when it is unpaired, and says
/// whether any had it. Paired again, it starts with nothing to run. The
/// commands stay on this computer: unpairing one sends no text to another.
pub fn forget(projects: &mut [Project], computer: InstanceId) -> bool {
    let mut changed = false;
    for c in projects.iter_mut().flat_map(|p| p.commands.iter_mut()) {
        let Some(r) = &mut c.remote else { continue };
        let before = r.computers.len();
        r.computers.retain(|id| *id != computer);
        changed |= r.computers.len() != before;
        changed |= r.with.take_if(|id| *id == computer).is_some();
        // It stays here whoever runs it, so there is nothing to keep.
        if c.chain.is_some() && r.computers.is_empty() {
            c.remote = None;
        }
    }
    changed
}

/// This computer's user deleted `c`. A deletion goes to the other
/// computers with the command's text, and one kept here has text they
/// were never sent, so none of it is left to send.
pub fn deleted_here(c: &mut Command) {
    if kept_here(c) {
        c.label.clear();
        c.line.clear();
        c.description.clear();
        c.input_types.clear();
    }
    c.chain = None;
    c.linked_to = None;
    c.deleted = true;
    c.confirm = false;
    c.minimum_s = None;
    c.remote = None;
}

/// `c` as other computers get it: without what only this computer keeps,
/// and one kept here as a deletion with nothing of its text.
pub fn as_sent(c: &Command) -> Command {
    let plain = Command {
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        remote: None,
        ..c.clone()
    };
    if !kept_here(c) {
        return plain;
    }
    Command {
        label: String::new(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        linked_to: None,
        deleted: true,
        ..plain
    }
}

/// `c` as taken in from another computer: what a computer keeps to itself
/// about its own copy means nothing here, and above all gives no one the
/// right to run anything on this computer.
pub fn from_peer(c: &Command) -> Command {
    Command {
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        remote: None,
        ..c.clone()
    }
}

#[cfg(test)]
#[path = "remote_commands_tests.rs"]
mod tests;
