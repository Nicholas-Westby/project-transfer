//! Which computers a built-in command goes between, in the one set of
//! words that its row, its name in a short list, the sheets and a proposal
//! all use. "Pull" and "push" alone leave a reader to work out whose pull
//! or push it is: that of the computer that asks, which is not the one
//! that keeps the command and lists it among its own.

use super::{COMPARE_PROJECT, PULL_FILES, PUSH_FILES, TRANSFER_STATUS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    /// Files go from this computer to the other one.
    FromHere,
    /// Files come from the other computer to this one.
    ToHere,
    /// Nothing moves: it looks at the copies on both.
    Copies,
}

impl Between {
    /// What the built-in command `kind` does, seen from this computer, which
    /// keeps it for others or else has it offered. None for one that goes
    /// between no computers, or that this version doesn't know.
    pub fn of(kind: &str, kept_here: bool) -> Option<Between> {
        Some(match (kind, kept_here) {
            (PULL_FILES, true) | (PUSH_FILES, false) => Between::FromHere,
            (PULL_FILES, false) | (PUSH_FILES, true) => Between::ToHere,
            (COMPARE_PROJECT | TRANSFER_STATUS, _) => Between::Copies,
            _ => return None,
        })
    }

    /// Both ends, `other` being the far one: "From Laptop to this computer".
    pub fn said(self, other: &str) -> String {
        match self {
            Between::FromHere => format!("From this computer to {other}"),
            Between::ToHere => format!("From {other} to this computer"),
            Between::Copies => format!("Between the copies on this computer and {other}"),
        }
    }

    /// The same for a command kept here for the computers `names`, with who
    /// starts it: nobody here can, whatever its name says.
    pub fn for_ticked(self, names: &[String], gated: bool) -> String {
        let (ends, asks) = match names {
            [] => {
                let ends = self.said("another computer");
                return format!("{ends}, once you tick one in Edit");
            }
            [one] => (self.said(one), "when that computer asks"),
            [rest @ .., last] => (
                self.said(&format!("{} or {last}", rest.join(", "))),
                "when one of them asks",
            ),
        };
        let approval = if gated { " and you approve" } else { "" };
        format!("{ends}, {asks}{approval}")
    }
}

#[cfg(test)]
#[path = "remote_commands_between_tests.rs"]
mod tests;
