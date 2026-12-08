//! What a person writes for a command: its label, the command line, and
//! what it is for. The editors hand it to the core whole, so its parts
//! can't be mixed up on the way.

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
}

impl CommandText {
    pub fn new(label: impl Into<String>, line: impl Into<String>) -> CommandText {
        CommandText {
            label: label.into(),
            line: line.into(),
            description: String::new(),
        }
    }

    pub fn described(self, description: impl Into<String>) -> CommandText {
        CommandText {
            description: description.into(),
            ..self
        }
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
        CommandText {
            label: self.label.trim().to_string(),
            line: self.line.trim().replace("\r\n", "\n"),
            description: description
                .chars()
                .take(MAX_COMMAND_DESCRIPTION_CHARS)
                .collect(),
        }
    }
}

impl Command {
    pub fn text(&self) -> CommandText {
        CommandText {
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
        }
    }
}

impl SharedCommand {
    pub fn text(&self) -> CommandText {
        CommandText {
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
        }
    }
}

#[cfg(test)]
#[path = "command_text_tests.rs"]
mod tests;
