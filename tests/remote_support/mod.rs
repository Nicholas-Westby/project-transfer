//! A host that keeps commands and a sandbox that runs them, on 127.0.0.1.
//! Neither may push to or pull from the other: running a command is
//! allowed per command, whatever else is.
#![allow(dead_code)]

use crate::chain_support::{named, new_chain_in};
use crate::core_support::{NONE, pairing_between, start, start_with_api, wait};
use project_transfer::chain::Chain;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore, CommandRun, RunStatus};
use project_transfer::model::{CommandId, InstanceId, ProjectId};
use project_transfer::protocol::RunOf;
use std::path::Path;

pub struct Pair {
    pub host: AppCore,
    pub sandbox: AppCore,
    pub host_id: InstanceId,
    pub sandbox_id: InstanceId,
}

/// Paired, sharing nothing, with the host selected on the sandbox.
pub fn paired(dh: &Path, ds: &Path) -> Pair {
    paired_cores(start(dh), start(ds))
}

/// The same, with a sandbox that answers other programs on it.
pub fn paired_with_api(dh: &Path, ds: &Path) -> Pair {
    paired_cores(start(dh), start_with_api(ds))
}

pub fn paired_cores(host: AppCore, sandbox: AppCore) -> Pair {
    let (sandbox, host) = pairing_between(sandbox, host, NONE);
    host.act(Action::AnswerPair(Some(NONE)));
    sandbox.act(Action::ConfirmPairCode(true));
    let (host_id, sandbox_id) = (host.state().me.id, sandbox.state().me.id);
    wait(&sandbox, "the host to be online", |s| {
        s.peer(host_id).is_some_and(|v| v.online)
    });
    wait(&host, "the host to list the sandbox", |s| {
        s.peer(sandbox_id).is_some()
    });
    Pair {
        host,
        sandbox,
        host_id,
        sandbox_id,
    }
}

/// One more computer, started in `dir` and paired with `sandbox`, which
/// shares nothing with it either.
pub fn another(sandbox: &AppCore, dir: &Path) -> AppCore {
    pair_with(sandbox, start(dir))
}

/// `other`, paired with `sandbox` the same way.
pub fn pair_with(sandbox: &AppCore, other: AppCore) -> AppCore {
    let other_id = other.state().me.id;
    sandbox.act(Action::DismissPairing);
    sandbox.act(Action::AddByAddress(format!("127.0.0.1:{}", other.port())));
    wait(sandbox, "the other computer to be found", |s| {
        s.discovered.iter().any(|d| d.id == other_id)
    });
    let found = sandbox.state().discovered.clone();
    let target = found.into_iter().find(|d| d.id == other_id).unwrap();
    sandbox.act(Action::Pair {
        target,
        requested: NONE,
        offered: NONE,
    });
    wait(&other, "the pairing prompt", |s| s.pair_prompt.is_some());
    other.act(Action::AnswerPair(Some(NONE)));
    wait(sandbox, "the other computer's answer", |s| {
        s.pairing.as_ref().is_some_and(|p| p.other_accepted)
    });
    sandbox.act(Action::ConfirmPairCode(true));
    // The host stays the selected one, so only being paired shows.
    wait(sandbox, "the other computer to be paired", |s| {
        s.peer(other_id).is_some()
    });
    let sandbox_id = sandbox.state().me.id;
    wait(&other, "the other computer to list the sandbox", |s| {
        s.peer(sandbox_id).is_some()
    });
    other
}

/// A project on `core` whose primary folder exists.
pub fn project(core: &AppCore, dir: &Path, name: &str) -> ProjectId {
    let folder = dir.join("src").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    core.act(Action::CreateProject {
        name: name.into(),
        folder,
    });
    core.settle();
    let s = core.state();
    s.projects.iter().find(|p| p.name == name).unwrap().id
}

pub fn command(core: &AppCore, project: ProjectId, label: &str, line: &str) -> CommandId {
    let text = CommandText::new(label, line).described(format!("What {label} is for"));
    command_with(core, project, text)
}

pub fn command_with(core: &AppCore, project: ProjectId, text: CommandText) -> CommandId {
    let label = text.label.clone();
    core.act(Action::AddCommand(project, text));
    core.settle();
    let s = core.state();
    let p = s.project(project).unwrap();
    p.commands.iter().find(|c| c.label == label).unwrap().id
}

impl Pair {
    /// A command on the host that the sandbox may run.
    pub fn offered(&self, project: ProjectId, label: &str, line: &str) -> CommandId {
        let text = CommandText::new(label, line).described(format!("What {label} is for"));
        self.offered_with(project, text)
    }

    pub fn offered_with(&self, project: ProjectId, text: CommandText) -> CommandId {
        let id = command_with(&self.host, project, text);
        self.host
            .act(Action::AllowRemoteRuns(project, id, vec![self.sandbox_id]));
        self.host.settle();
        self.sandbox.act(Action::SelectPeer(self.host_id));
        let host = self.host_id;
        wait(&self.sandbox, "the sandbox to hear of the command", |s| {
            let known = s.remote_commands.get(&host);
            known.is_some_and(|all| all.iter().any(|c| c.id == id))
        });
        id
    }

    pub fn run(&self, project: ProjectId, command: CommandId, inputs: &[(&str, &str)]) {
        self.run_with_files(project, command, inputs, Vec::new());
    }

    /// A chain on the host that the sandbox may run, with the stamp the
    /// sandbox knows it by.
    pub fn offered_chain(&self, project: ProjectId, label: &str, steps: Chain) -> CommandId {
        let host = self.host.state();
        let p = host.project(project).unwrap();
        let edit = new_chain_in(&host.projects, p, label, steps, &[self.sandbox_id]);
        drop(host);
        self.host.act(Action::SaveChain(edit.into()));
        self.host.settle();
        let host = self.host.state();
        let id = named(host.project(project).unwrap(), label);
        drop(host);
        self.sandbox.act(Action::SelectPeer(self.host_id));
        wait(&self.sandbox, "the sandbox to hear of the chain", |s| {
            let known = s.remote_commands.get(&self.host_id);
            known.is_some_and(|all| all.iter().any(|c| c.id == id))
        });
        id
    }

    /// The stamp of the chain `command` as the sandbox last heard of it.
    pub fn stamp(&self, command: CommandId) -> Option<String> {
        let s = self.sandbox.state();
        let known = s.remote_commands.get(&self.host_id)?;
        let outline = known.iter().find(|c| c.id == command)?.chain.as_ref()?;
        Some(outline.stamp.clone())
    }

    /// The same with files chosen for the inputs that take them, by their
    /// full paths on the sandbox.
    pub fn run_with_files(
        &self,
        project: ProjectId,
        command: CommandId,
        inputs: &[(&str, &str)],
        files: Vec<(String, Vec<std::path::PathBuf>)>,
    ) {
        self.sandbox.act(Action::RunRemote {
            peer: self.host_id,
            run: RunOf {
                project,
                command,
                chain: self.stamp(command),
                inputs: inputs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            },
            files,
        });
        // Shown from here on, so `finished` sees this run and not the one
        // before it.
        self.sandbox.settle();
    }

    /// The sandbox's view of its run of `command`, once it is over.
    pub fn finished(&self, command: CommandId) -> CommandRun {
        let find = |s: &project_transfer::core::UiState| {
            s.remote_runs.iter().find_map(|(&(peer, _, cmd), run)| {
                (peer == self.host_id && cmd == command && run.status != RunStatus::Running)
                    .then(|| run.clone())
            })
        };
        wait(&self.sandbox, "the run to end", |s| find(s).is_some());
        find(&self.sandbox.state()).unwrap()
    }
}

pub fn printed(run: &CommandRun) -> Vec<(bool, &str)> {
    run.lines
        .iter()
        .map(|l| (l.stderr, l.text.as_str()))
        .collect()
}

pub fn said(core: &AppCore, part: &str) -> bool {
    core.state().activity.iter().any(|l| l.text.contains(part))
}
