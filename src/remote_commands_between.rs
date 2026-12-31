//! Which computers a built-in command goes between, in the one set of
//! words that its row, its name in a short list, the sheets and a proposal
//! all use. "Pull" and "push" alone leave a reader to work out whose pull
//! or push it is: that of the computer that asks, which is not the one
//! that keeps the command and lists it among its own. Also which of them
//! need no approval for it.

use super::{COMPARE_PROJECT, PULL_FILES, PUSH_FILES, TRANSFER_STATUS};
use super::{CONTINUOUS_PULL, CONTINUOUS_PUSH};
use crate::model::Permissions;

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
            (PULL_FILES | CONTINUOUS_PUSH, true) | (PUSH_FILES, false) => Between::FromHere,
            (PULL_FILES, false) | (PUSH_FILES | CONTINUOUS_PULL, true) => Between::ToHere,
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
    /// starts it: nobody here can, whatever its name says. This computer's
    /// user approves what those of them ask for that are in `waits` too.
    pub fn for_ticked(self, names: &[String], waits: &[String]) -> String {
        let asks = match names {
            [] => {
                let ends = self.said("another computer");
                return format!("{ends}, once you tick one in Edit");
            }
            [_] => "when that computer asks",
            _ => "when one of them asks",
        };
        let approval = match waits.len() {
            0 => String::new(),
            n if n == names.len() => " and you approve".into(),
            _ => format!(" and, for {}, you approve", listed(waits, "or")),
        };
        format!("{}, {asks}{approval}", self.said(&listed(names, "or")))
    }
}

/// Whether a computer allowed `may` for every project can do by that what
/// the built-in command `kind` is for. Then nobody here is asked, also
/// where the command needs approval.
pub fn may_anyway(may: Permissions, kind: &str) -> bool {
    match kind {
        PULL_FILES => may.may_pull_from_me,
        PUSH_FILES => may.may_push_to_me,
        _ => false,
    }
}

/// Those `names` for which `may_anyway` says so of `kind`: "Laptop can pull
/// from this computer anyway, without your approval".
pub fn anyway(names: &[String], kind: &str) -> String {
    let does = match kind {
        PUSH_FILES => "push to",
        _ => "pull from",
    };
    let who = listed(names, "and");
    format!("{who} can {does} this computer anyway, without your approval")
}

/// "Laptop, Sandbox or Studio", with `or` before the last.
fn listed(names: &[String], or: &str) -> String {
    match names {
        [rest @ .., last] if !rest.is_empty() => format!("{} {or} {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

#[cfg(test)]
#[path = "remote_commands_between_tests.rs"]
mod tests;
