//! A step that the app does itself: a push or a pull of the chain's
//! project, a look at how its two copies differ, a report on this computer
//! or a backup. The step says all of it, also which paired computer it is
//! with. The built-in commands in a project's list have no part in it, as
//! most of those say what other computers may do here.

use super::{Ready, Shown, runs_in};
use crate::model::{Command, InstanceId, Os, Peer, Project};
use crate::remote_commands::{self as known, for_a_step};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::{Builder, Uuid};

/// What such a step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    PushFiles,
    PullFiles,
    CompareProject,
    TransferStatus,
    Environment,
    Backup,
    /// What only a later version of the app does.
    #[serde(other)]
    Unknown,
}

impl Task {
    /// Those with a paired computer, in the order a person chooses from.
    pub const WITH_A_COMPUTER: [Task; 4] = [
        Task::PushFiles,
        Task::PullFiles,
        Task::CompareProject,
        Task::TransferStatus,
    ];
    /// Those on this computer alone.
    pub const ALONE: [Task; 2] = [Task::Environment, Task::Backup];

    /// As it is saved, and as the control API has it.
    pub fn word(self) -> &'static str {
        match self {
            Task::PushFiles => known::PUSH_FILES,
            Task::PullFiles => known::PULL_FILES,
            Task::CompareProject => known::COMPARE_PROJECT,
            Task::TransferStatus => known::TRANSFER_STATUS,
            Task::Environment => known::ENVIRONMENT,
            Task::Backup => "backup",
            Task::Unknown => "unknown",
        }
    }

    pub fn of(word: &str) -> Option<Task> {
        let mut all = Task::WITH_A_COMPUTER.into_iter().chain(Task::ALONE);
        all.find(|t| t.word() == word)
    }

    pub fn needs_computer(self) -> bool {
        Task::WITH_A_COMPUTER.contains(&self)
    }

    /// Whether it writes files of the project, here or there.
    pub fn copies(self) -> bool {
        matches!(self, Task::PushFiles | Task::PullFiles)
    }

    /// "Push files to Laptop", or without a name what the app calls it.
    pub fn title(self, with: Option<&str>) -> String {
        let (label, way) = match self {
            Task::PushFiles => (known::PUSH_FILES_LABEL, "to"),
            Task::PullFiles => (known::PULL_FILES_LABEL, "from"),
            Task::CompareProject => (known::COMPARE_PROJECT_LABEL, "with"),
            Task::TransferStatus => (known::TRANSFER_STATUS_LABEL, "with"),
            Task::Environment => return known::ENVIRONMENT_LABEL.into(),
            Task::Backup => return "Backup".into(),
            Task::Unknown => return "Unknown built-in step".into(),
        };
        match with {
            Some(name) => format!("{label} {way} {name}"),
            None => label.into(),
        }
    }
}

/// The paired computer a step is with. It goes by its id. The name is the
/// one it had last (`called`), so that the chain can still be read once the
/// two are no longer paired.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct With {
    pub id: InstanceId,
    pub name: String,
}

impl With {
    pub fn of(p: &Peer) -> With {
        With {
            id: p.id,
            name: p.name.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltIn {
    pub task: Task,
    /// None for what needs no other computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<With>,
    /// A push or a pull also replaces and removes what the computer that
    /// receives it changed or added itself. Nobody looks a chain's transfer
    /// over, so without this it copies nothing where there is such a file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
}

impl BuiltIn {
    pub fn alone(task: Task) -> BuiltIn {
        BuiltIn {
            task,
            with: None,
            over: false,
        }
    }

    pub fn with(task: Task, id: InstanceId, name: &str) -> BuiltIn {
        let name = name.into();
        BuiltIn {
            with: Some(With { id, name }),
            ..BuiltIn::alone(task)
        }
    }

    pub fn title(&self) -> String {
        self.task.title(self.with.as_ref().map(|w| w.name.as_str()))
    }

    /// The computer whose own changes it replaces, where it does that.
    pub fn goes_over(&self) -> Option<&str> {
        let with = self.with.as_ref().map(|w| w.name.as_str());
        match self.task {
            _ if !self.over => None,
            Task::PushFiles => with,
            Task::PullFiles => Some("this computer"),
            _ => None,
        }
    }

    /// One or two sentences on what it does, for this computer's user.
    pub fn about(&self) -> String {
        self.about_on("this computer")
    }

    /// The same where the computer called `on` runs the chain.
    pub fn about_on(&self, on: &str) -> String {
        let with = self.with.as_ref();
        self.said(on, with.map_or("that computer", |w| &w.name))
    }

    /// The same for a version of the app without such steps, which shows it
    /// where a script would be. A name could pass for an input there.
    fn told(&self) -> String {
        let what = self.said("the computer that runs the chain", "the one it names");
        format!("Built-in step. {what}")
    }

    fn said(&self, on: &str, with: &str) -> String {
        let copies = |from: &str, to: &str| match self.over {
            true => format!(
                "Makes the project's files on {to} like those on {from}, also over changes made \
                 on {to}."
            ),
            false => format!(
                "Makes the project's files on {to} like those on {from}. If {to} has changes of \
                 its own, nothing is copied and the step fails."
            ),
        };
        match self.task {
            Task::PushFiles => copies(on, with),
            Task::PullFiles => copies(with, on),
            Task::CompareProject => {
                format!("Lists the files that differ between {on} and {with}. Passes if none do.")
            }
            Task::TransferStatus => format!(
                "Checks which way files would go between {on} and {with}. Passes if the copies \
                 match."
            ),
            Task::Environment => format!(
                "Lists the system, processor, memory, volumes, shells and developer tools of \
                 {on}, with their versions."
            ),
            Task::Backup => format!(
                "Saves the projects, commands and settings of {on} as a file in its data folder, \
                 which keeps the newest 10."
            ),
            Task::Unknown => {
                "This version of Project Transfer doesn't know what this step does.".into()
            }
        }
    }

    /// What stands for it where a step names a command by its id: always the
    /// same for the same step, and nobody's command.
    pub(super) fn id(&self) -> Uuid {
        let mut hash = blake3::Hasher::new();
        hash.update(self.task.word().as_bytes());
        if let Some(with) = &self.with {
            hash.update(with.id.as_bytes());
        }
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&hash.finalize().as_bytes()[..16]);
        Builder::from_random_bytes(bytes).into_uuid()
    }

    /// The command that a run of it goes by, which no project has.
    fn command(&self) -> Command {
        Command {
            id: self.id(),
            ..for_a_step(self.task.word(), &self.title())
        }
    }

    /// For a step of a chain of `p`.
    pub(super) fn ready(&self, p: &Project) -> Ready {
        Ready {
            command: self.command(),
            project: p.id,
            from: None,
            primary: p.primary,
            folder: runs_in(p).map(PathBuf::from),
            built_in: Some(self.clone()),
        }
    }

    pub fn shown(&self) -> Shown {
        Shown {
            label: self.title(),
            line: self.about(),
            description: String::new(),
            input_types: Vec::new(),
            created_on: Os::current(),
            project: None,
            folder: None,
            built_in: Some(self.clone()),
        }
    }

    /// `shown` for a paired computer, which is told no other one's id.
    pub(super) fn shown_elsewhere(&self) -> Shown {
        let mut told = self.clone();
        if let Some(with) = &mut told.with {
            with.id = Uuid::nil();
        }
        Shown {
            line: self.told(),
            built_in: Some(told),
            ..self.shown()
        }
    }
}

#[cfg(test)]
#[path = "built_in_tests.rs"]
mod tests;
