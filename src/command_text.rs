//! What a person writes for a command: its label, the command line, what
//! it is for, and what its inputs may be given. The editors hand it to the
//! core whole, so its parts can't be mixed up on the way.

use crate::input_types::{self, TypedInput};
use crate::model::{Command, SharedCommand};

/// Room for a sentence or two under a command. Held to wherever a person
/// types one; a copy from the other computer comes as it is, as its label
/// and command line do.
pub const MAX_COMMAND_DESCRIPTION_CHARS: usize = 500;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandText {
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

    /// Whether it can be saved: the description is optional.
    pub fn filled(&self) -> bool {
        !self.label.trim().is_empty() && !self.line.trim().is_empty()
    }

    /// As saved. A script pasted from a Windows file brings carriage
    /// returns, which a shell elsewhere takes as part of each line, so its
    /// line ends are made plain.
    pub fn tidied(&self) -> CommandText {
        let description = self.description.trim();
        let line = self.line.trim().replace("\r\n", "\n");
        CommandText {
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
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
            types: self.input_types.clone(),
        }
    }
}

#[cfg(test)]
#[path = "command_text_tests.rs"]
mod tests;
