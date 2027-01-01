//! What a person writes for a command: its label, the command line, what
//! it is for, and what its inputs may be given. The editors hand it to the
//! core whole, so its parts can't be mixed up on the way.

use crate::input_types::{self, TypedInput};
use crate::model::{Command, SharedCommand};
use crate::proposals::long_label;
use crate::secrets::{self, Secret, SecretId};

/// Room for a sentence or two under a command. Held to wherever a person
/// types one; a copy from the other computer comes as it is, as its label
/// and command line do.
pub const MAX_COMMAND_DESCRIPTION_CHARS: usize = 500;

/// What is wrong with how long `name` is, for a command or a chain that is
/// called `was` if it is there already. Other computers keep the start of
/// a longer one only. The name it has is its user's to keep, however long,
/// until they edit it.
pub fn name_problem(name: &str, was: Option<&str>) -> Option<String> {
    match was == Some(name.trim()) {
        true => None,
        false => long_label(name),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandText {
    pub local: Local,
    pub confirm: bool,
    /// Like the run hash this stays here even when the command travels.
    pub minimum_s: Option<std::num::NonZeroU32>,
    pub label: String,
    pub line: String,
    /// What the command is for, or nothing.
    pub description: String,
    /// The types its inputs were given; an input without one takes any text.
    pub types: Vec<TypedInput>,
}

impl CommandText {
    pub fn new(label: impl Into<String>, line: impl Into<String>) -> CommandText {
        CommandText {
            local: Local::default(),
            confirm: false,
            minimum_s: None,
            label: label.into(),
            line: line.into(),
            description: String::new(),
            types: Vec::new(),
        }
    }

    pub fn described(self, description: impl Into<String>) -> CommandText {
        CommandText {
            description: description.into(),
            ..self
        }
    }

    pub fn typed(self, types: Vec<TypedInput>) -> CommandText {
        CommandText { types, ..self }
    }

    /// Whether it can be saved, for a command that is called `was` if it is
    /// there already: the description is optional.
    pub fn savable(&self, was: Option<&str>) -> bool {
        let filled = !self.label.trim().is_empty() && !self.line.trim().is_empty();
        filled && name_problem(&self.label, was).is_none()
    }

    /// As saved. A script pasted from a Windows file brings carriage
    /// returns, which a shell elsewhere takes as part of each line, so its
    /// line ends are made plain.
    pub fn tidied(&self) -> CommandText {
        let description = self.description.trim();
        let line = self.line.trim().replace("\r\n", "\n");
        CommandText {
            local: self.local.for_line(&line),
            confirm: self.confirm,
            minimum_s: self.minimum_s,
            label: self.label.trim().to_string(),
            description: description
                .chars()
                .take(MAX_COMMAND_DESCRIPTION_CHARS)
                .collect(),
            // A type outlives neither its input nor a change of its name.
            types: input_types::for_line(&self.types, &line),
            line,
        }
    }
}

impl Command {
    pub fn text(&self) -> CommandText {
        CommandText {
            local: self.local(),
            confirm: self.confirm,
            minimum_s: self.minimum_s,
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
            types: self.input_types.clone(),
        }
    }
}

impl SharedCommand {
    pub fn text(&self) -> CommandText {
        CommandText {
            confirm: false,
            minimum_s: None,
            local: Local {
                hidden: matches!(self.local, Some(crate::model::LocalShare::Hidden)),
                ..Default::default()
            },
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
            types: self.input_types.clone(),
        }
    }
}

/// Per-project settings, including values that callers never supply.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Local {
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub values: std::collections::BTreeMap<String, String>,
    /// The shared secrets it gets, whether or not its script names them:
    /// a program that the script starts may read one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<SecretId>,
}

impl std::fmt::Debug for Local {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Local")
            .field("hidden", &self.hidden)
            .field("variables", &self.values.keys())
            .field("secrets", &self.secrets.len())
            .finish()
    }
}

impl Local {
    /// Whether nothing of it has to stay on this computer. A variable the
    /// script only names has no saved value: `for_line` lists it empty,
    /// which must not keep the command here like a host setting does.
    pub fn empty(&self) -> bool {
        !self.hidden && self.values.values().all(String::is_empty) && self.secrets.is_empty()
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self
            .values
            .values()
            .any(|v| v.contains('\0') || v.len() > crate::remote_commands::MAX_INPUT_BYTES)
        {
            return Err("Use configuration values of up to 16 KiB without null characters.".into());
        }
        Ok(())
    }

    pub fn for_line(&self, line: &str) -> Self {
        let values = crate::command_inputs::configuration(line)
            .into_iter()
            .map(|input| {
                let value = self.values.get(&input.var).cloned().unwrap_or_default();
                (input.var, value)
            })
            .collect();
        Self {
            hidden: self.hidden,
            values,
            secrets: self.secrets.clone(),
        }
    }
}

impl Command {
    pub fn local(&self) -> Local {
        self.remote
            .as_ref()
            .map(|r| r.local.clone())
            .unwrap_or_default()
    }

    pub fn hidden(&self) -> bool {
        self.remote.as_ref().is_some_and(|r| r.local.hidden)
    }

    /// Only declared CONFIG_ variables and the shared secrets that its user
    /// added may reach the shell. Even a backup with arbitrary keys cannot
    /// override PATH or an INPUT_ variable.
    pub(crate) fn environment(
        &self,
        inputs: Vec<(String, String)>,
        shared: &[Secret],
    ) -> Vec<(String, String)> {
        let env = self.environment_over(inputs, |var| std::env::var_os(var).is_some());
        secrets::merged(self, env, shared)
    }

    /// A variable with no saved value is set empty, so that a script naming
    /// it still runs under `set -u`, unless `inherited` says this app's own
    /// environment has it: a script written before saved values, which
    /// reads `$CONFIG_HOME` from there, must not get an empty one instead.
    fn environment_over(
        &self,
        mut inputs: Vec<(String, String)>,
        inherited: impl Fn(&str) -> bool,
    ) -> Vec<(String, String)> {
        let saved = self.local().for_line(&self.line).values;
        let set = |(var, value): &(String, String)| !value.is_empty() || !inherited(var);
        inputs.extend(saved.into_iter().filter(set));
        inputs
    }
}

#[cfg(test)]
#[path = "command_text_tests.rs"]
mod tests;
