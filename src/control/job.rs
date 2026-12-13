//! A transfer a program asked for through the control API, as its answer
//! and the window name it: which way it goes, with which computer, and of
//! which project. A pull and a push are told in the same words with the
//! two computers' parts swapped, so each is said once, here.

use super::commands::Offered;
use crate::model::{CommandId, Direction, InstanceId, ProjectId};

/// A transfer a program asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub direction: Direction,
    pub computer: InstanceId,
    pub computer_name: String,
    /// The project's id, which both computers have for it once the
    /// transfer has matched the two.
    pub project: ProjectId,
    pub project_name: String,
    /// The built-in command a program ran, which its answer names: none for a
    /// transfer asked for as one.
    pub command: Option<RanAs>,
}

/// The built-in command a transfer ran as.
#[derive(Clone, Debug, PartialEq)]
pub struct RanAs {
    pub id: CommandId,
    pub label: String,
    pub builtin: Option<String>,
}

impl Job {
    /// The transfer a program asked for by running a built-in command.
    pub fn of_builtin(cmd: &Offered) -> Job {
        let c = &cmd.command;
        Job {
            direction: if c.builtin.as_deref() == Some(crate::remote_commands::PUSH_FILES) {
                Direction::Push
            } else {
                Direction::Pull
            },
            computer: cmd.computer,
            computer_name: cmd.computer_name.clone(),
            project: c.project,
            project_name: c.project_name.clone(),
            command: Some(RanAs {
                id: c.id,
                label: c.label.clone(),
                builtin: c.builtin.clone(),
            }),
        }
    }

    pub fn pulls(&self) -> bool {
        self.direction == Direction::Pull
    }

    /// "pull" or "push".
    pub fn verb(&self) -> &'static str {
        verb(self.direction)
    }

    /// "pulled" or "pushed".
    pub fn done(&self) -> &'static str {
        done(self.direction)
    }

    /// The computer the files go to, as a sentence names it.
    pub fn to(&self) -> &str {
        match self.direction {
            Direction::Pull => "this computer",
            Direction::Push => &self.computer_name,
        }
    }

    /// The computer they come from.
    pub fn from(&self) -> &str {
        match self.direction {
            Direction::Pull => &self.computer_name,
            Direction::Push => "this computer",
        }
    }

    /// The other computer, after "from" or "to": "from Desktop" for a
    /// pull, "to Desktop" for a push.
    pub fn with(&self) -> String {
        match self.direction {
            Direction::Pull => format!("from {}", self.computer_name),
            Direction::Push => format!("to {}", self.computer_name),
        }
    }

    /// The program's request, as the window tells it: "A program on this
    /// computer asked to pull `garden` from Desktop".
    pub fn asked(&self) -> String {
        asked(self.direction, &self.project_name, &self.computer_name)
    }

    /// How the answer's error names what was asked for: "`Pull files`"
    /// for the built-in command, "The push" for a transfer.
    pub fn named(&self) -> String {
        match &self.command {
            Some(c) => format!("`{}`", c.label),
            None => format!("The {}", self.verb()),
        }
    }
}

/// "pull" or "push".
pub fn verb(direction: Direction) -> &'static str {
    match direction {
        Direction::Pull => "pull",
        Direction::Push => "push",
    }
}

/// "pulled" or "pushed".
pub fn done(direction: Direction) -> &'static str {
    match direction {
        Direction::Pull => "pulled",
        Direction::Push => "pushed",
    }
}

/// A program's request as the window tells it, before the project it
/// names is known to be one.
pub fn asked(direction: Direction, project: &str, computer: &str) -> String {
    let with = match direction {
        Direction::Pull => "from",
        Direction::Push => "to",
    };
    format!(
        "A program on this computer asked to {} `{project}` {with} {computer}",
        verb(direction)
    )
}

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;
