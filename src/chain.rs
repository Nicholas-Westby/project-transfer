//! Local chains reference project commands by id. No script is assembled
//! from their labels, arguments or output.
use crate::model::{Command, CommandId, Project};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    #[default]
    Always,
    Success,
    Failure,
    AllPassed,
    AnyFailed,
}

impl When {
    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::AllPassed => "All passed",
            Self::AnyFailed => "Any failed",
            Self::Success => "On success",
            Self::Failure => "On failure",
        }
    }

    /// Skipping a step leaves the last actual result in place. The first
    /// step or group always runs, even after moving it to the front.
    pub fn allows(self, previous: Option<bool>, passed: bool) -> bool {
        match previous {
            None => true,
            Some(ok) => match self {
                Self::Always => true,
                Self::Success => ok,
                Self::Failure => !ok,
                Self::AllPassed => passed,
                Self::AnyFailed => !passed,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub command: CommandId,
    pub when: When,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub when: When,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub values: Vec<(String, String)>,
    pub files: Vec<(String, Vec<PathBuf>)>,
}

/// A command can occur twice with different inputs. File transfers,
/// other chains and deleted commands are never executable steps.
pub fn eligible(c: &Command) -> bool {
    !c.deleted && c.chain.is_none() && crate::remote_commands::builtin(c).is_none()
}

pub fn member(p: &Project, id: CommandId) -> Option<&Command> {
    p.commands.iter().find(|c| c.id == id && eligible(c))
}

impl Chain {
    pub fn len_steps(&self) -> usize {
        self.groups.iter().map(|g| g.steps.len()).sum()
    }

    pub fn check(&self, p: &Project) -> Result<(), String> {
        if self.groups.is_empty() {
            return Err("Add a group to the chain.".into());
        }
        for (i, group) in self.groups.iter().enumerate() {
            if group.name.trim().is_empty() {
                return Err(format!("Give group {} a name.", i + 1));
            }
            if group.steps.is_empty() {
                return Err(format!("Add a command to {}.", group.name));
            }
            for (j, step) in group.steps.iter().enumerate() {
                if member(p, step.command).is_none() {
                    return Err(format!(
                        "Step {} in {} is unavailable. Edit the chain to replace or remove it.",
                        j + 1,
                        group.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// Bind review to the order, conditions, exact commands, input types
    /// and working directory the user saw. Last-run history is irrelevant.
    pub fn review(&self, p: &Project) -> Result<String, String> {
        self.check(p)?;
        let root = p
            .folders
            .iter()
            .find(|f| f.id == p.primary)
            .and_then(|f| f.local_path.as_ref())
            .ok_or("Set the primary folder before running this chain.")?;
        let mut hash = blake3::Hasher::new();
        serde_json::to_writer(&mut hash, &(p.id, p.primary, root, self))
            .map_err(|e| e.to_string())?;
        for step in self.groups.iter().flat_map(|g| &g.steps) {
            let c = member(p, step.command).expect("checked");
            serde_json::to_writer(
                &mut hash,
                &(
                    &c.label,
                    &c.line,
                    &c.description,
                    c.created_on,
                    &c.input_types,
                ),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(hash.finalize().to_hex().to_string())
    }
}
