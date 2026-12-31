//! Which command a step runs: one of the chain's own project, or one of
//! another project on this computer, which then runs in that project's
//! folder.
//!
//! No step's command is looked up by its id alone. A transfer can bring one
//! id into two projects, and the text and the folder of the wrong one would
//! run.

use super::{BuiltIn, Repeat, Shown, Step, When, eligible, titled};
use crate::model::{Command, CommandId, FolderId, Project, ProjectId};
use crate::proposals::Runs;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CommandRef {
    #[serde(rename = "command")]
    pub id: CommandId,
    /// None for the chain's own project, whatever id that has: a transfer
    /// can give it another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectId>,
}

impl From<CommandId> for CommandRef {
    /// A command of the chain's own project.
    fn from(id: CommandId) -> CommandRef {
        CommandRef { id, project: None }
    }
}

impl CommandRef {
    /// The command `id` of `project`, as a chain of `own` names it.
    pub fn new(project: ProjectId, id: CommandId, own: ProjectId) -> CommandRef {
        CommandRef {
            id,
            project: (project != own).then_some(project),
        }
    }

    /// The project it is of, in a chain of `own`.
    pub fn of(self, own: ProjectId) -> ProjectId {
        self.project.unwrap_or(own)
    }
}

/// A step's command as it is now, with the project it is of.
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub project: &'a Project,
    pub command: &'a Command,
    /// That this isn't the chain's own project.
    pub elsewhere: bool,
}

/// The command that a step of a chain of `p` names, if it can be a step.
/// `all` are the projects of this computer.
pub fn member<'a>(all: &'a [Project], p: &'a Project, which: CommandRef) -> Option<Found<'a>> {
    let other = which.project.filter(|id| *id != p.id);
    let project = match other {
        Some(id) => all.iter().find(|p| p.id == id)?,
        None => p,
    };
    let mut commands = project.commands.iter();
    let command = commands.find(|c| c.id == which.id && eligible(c))?;
    Some(Found {
        project,
        command,
        elsewhere: other.is_some(),
    })
}

/// The folder that the commands of `p` run in, if it has a place here.
pub fn runs_in(p: &Project) -> Option<&Path> {
    let primary = p.folders.iter().find(|f| f.id == p.primary)?;
    primary.local_path.as_deref()
}

impl<'a> Found<'a> {
    /// What its project is called, where a step has to say so.
    pub fn from(&self) -> Option<&'a str> {
        self.elsewhere.then_some(self.project.name.as_str())
    }

    /// Its name, and its project's where that isn't the chain's own.
    pub fn title(&self) -> String {
        titled(&self.command.label, self.from())
    }

    pub fn ready(&self) -> Ready {
        Ready {
            command: self.command.clone(),
            project: self.project.id,
            from: self.from().map(String::from),
            primary: self.project.primary,
            folder: runs_in(self.project).map(PathBuf::from),
            built_in: None,
        }
    }
}

/// A step's command as a run takes it along: with all that has to be the
/// same still when its turn comes.
#[derive(Clone, Debug)]
pub struct Ready {
    /// For `built_in`, one that no project has and that has no script.
    pub command: Command,
    pub project: ProjectId,
    /// What that project is called, where it isn't the chain's own.
    pub from: Option<String>,
    pub primary: FolderId,
    pub folder: Option<PathBuf>,
    /// What the app does for the step itself.
    pub built_in: Option<BuiltIn>,
}

impl Ready {
    /// Its command's name, and its project's where that isn't the chain's
    /// own.
    pub fn title(&self) -> String {
        titled(&self.command.label, self.from.as_deref())
    }
}

/// What stands for a command at a step, as the step is saved: as its
/// `command`, and beside it the project of one that isn't the chain's own,
/// or what the app does itself. An older version of the app reads past a
/// field it doesn't know. It then finds no such command in the chain's
/// project and says so, where another form of `command` would keep it from
/// reading its projects at all.
pub trait Written: Sized {
    type As: Serialize + DeserializeOwned + Clone;
    /// What stands for the project.
    type Of: Serialize + DeserializeOwned;
    /// What stands for something built in.
    type App: Serialize + DeserializeOwned;

    fn written(&self) -> InParts<'_, Self>;
    fn read(command: Self::As, project: Option<Self::Of>, app: Option<Self::App>) -> Self;
}

type InParts<'a, W> = (
    Cow<'a, <W as Written>::As>,
    Option<&'a <W as Written>::Of>,
    Option<&'a <W as Written>::App>,
);

/// For what says all there is to say of its command itself.
macro_rules! written_alone {
    ($($t:ty),*) => {$(
        impl Written for $t {
            type As = $t;
            type Of = ProjectId;
            type App = BuiltIn;

            fn written(&self) -> (Cow<'_, $t>, Option<&ProjectId>, Option<&BuiltIn>) {
                (Cow::Borrowed(self), None, None)
            }

            fn read(command: $t, _: Option<ProjectId>, _: Option<BuiltIn>) -> $t {
                command
            }
        }
    )*};
}

written_alone!(Shown, Runs);

/// `Step`, with what stands for its command in parts.
#[derive(Serialize, Deserialize)]
struct Parts<C, P, B> {
    command: C,
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    project: Option<P>,
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    built_in: Option<B>,
    when: When,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat: Option<Repeat>,
}

impl<C: Written> Serialize for Step<C> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let (command, project, built_in) = self.command.written();
        Parts {
            command,
            project,
            built_in,
            when: self.when,
            repeat: self.repeat,
        }
        .serialize(to)
    }
}

impl<'de, C: Written> Deserialize<'de> for Step<C> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Step<C>, D::Error> {
        let parts = Parts::<C::As, C::Of, C::App>::deserialize(from)?;
        Ok(Step {
            command: C::read(parts.command, parts.project, parts.built_in),
            when: parts.when,
            repeat: parts.repeat,
        })
    }
}

#[cfg(test)]
#[path = "command_ref_tests.rs"]
mod tests;
