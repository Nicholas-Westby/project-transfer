//! What the sheet of each built-in command that paired computers use says:
//! what it does, for whom, and what ticking a computer gives that away.

use crate::core::GrantKind;
use crate::remote_commands::{COMPARE_DESCRIPTION, ENVIRONMENT_DESCRIPTION, STATUS_DESCRIPTION};

pub(super) const PUSH_DOES: &str = "A ticked computer or a program on it can push files into this project's folders, even without general push permission. Only you can add or move these folders.";
pub(super) const PUSH_GIVES: &str = "A push can replace or delete any file in these folders without asking you, including files used by commands or other projects. Only tick computers you trust.";

pub(super) const WHAT_IT_DOES: &str = "A built-in command that runs nothing on this computer. A computer \
    ticked for it can copy this project's files from this computer to itself, whenever it or a \
    program on it asks, even if it may not pull otherwise.";

pub(super) const ENVIRONMENT_GIVES: &str = "It tells the names and sizes of this computer's volumes too. It tells no user name, no folder of yours and nothing that an environment variable holds.";

const EACH_NEEDS_YOU: &str = "Each transfer through this command needs your approval. General push and pull permissions are separate. Turn them off under Manage paired computers to restrict file access.";

pub(super) struct Words {
    kind: GrantKind,
    does: &'static str,
    /// Stands in the empty description.
    pub such_as: &'static str,
    /// What its rate limit is for, where it has one.
    pub limits: Option<&'static str>,
    /// What becomes of the project's folders, where it is about them.
    pub covers: Option<&'static str>,
    /// Over the boxes of the paired computers.
    pub may: &'static str,
    /// In place of them while no computer is paired.
    pub nobody: &'static str,
    gives: &'static str,
}

impl Words {
    pub fn of(kind: GrantKind) -> Words {
        const CHECK: Option<&str> =
            Some("Applies only to this check. Automatic checks and transfers stay separate.");
        match kind {
            GrantKind::Pull => Words {
                kind,
                does: WHAT_IT_DOES,
                such_as: "Copies this project's files to the requesting computer",
                limits: None,
                covers: Some("Check that each is a folder you mean to share, all of it."),
                may: "May pull from this computer",
                nobody: "Pair a computer to let it pull this project's files from this one.",
                gives: "A ticked computer can copy every file in this project's folders, also \
                    the ones the ignore list leaves out. It gets none of the commands and \
                    nothing outside these folders, and it can't move them: only you choose \
                    where this project's folders are.",
            },
            GrantKind::Push => Words {
                kind,
                does: PUSH_DOES,
                such_as: "Receives changes from the build computer",
                limits: None,
                covers: Some(
                    "Files arrive in these. Check that a push may change each one, all of it.",
                ),
                may: "May push to this computer",
                nobody: "Pair a computer to let it push files here.",
                gives: PUSH_GIVES,
            },
            GrantKind::Status => Words {
                kind,
                does: STATUS_DESCRIPTION,
                such_as: "Checks for changes before syncing",
                limits: CHECK,
                covers: Some("Only the overall result goes to the requesting computer."),
                may: "May check transfer status",
                nobody: "Pair a computer to let it check for changes.",
                gives: "Checks compare the project description and files using each computer's \
                    ignore rules. A check can read large folders. By asking many times, a \
                    ticked computer can work out how many files the project has and when it \
                    last changed. It grants no permission to push or pull.",
            },
            GrantKind::Compare => Words {
                kind,
                does: COMPARE_DESCRIPTION,
                such_as: "Lists changes without transferring files",
                limits: CHECK,
                covers: Some("The other computer can see names and fingerprints in these folders."),
                may: "May compare this project",
                nobody: "Pair a computer to let it compare this project.",
                gives: "A ticked computer can see relative paths and fingerprints of included \
                    files. Fingerprints can reveal predictable contents. Only you can place \
                    these folders. This grants no push or pull permission.",
            },
            GrantKind::Environment => Words {
                kind,
                does: ENVIRONMENT_DESCRIPTION,
                such_as: "Shows what this computer builds with",
                limits: Some("Applies to every start, also to yours."),
                covers: None,
                may: "Remote runs",
                nobody: "Pair a computer to let it run this here too.",
                gives: ENVIRONMENT_GIVES,
            },
        }
    }

    pub fn does(&self, gated: bool) -> &'static str {
        match self.kind {
            GrantKind::Pull | GrantKind::Push if gated => EACH_NEEDS_YOU,
            _ => self.does,
        }
    }

    /// What a ticked computer gets with it.
    pub fn gives(&self, gated: bool) -> &'static str {
        match self.kind {
            GrantKind::Push if gated => {
                "An approved push can replace or delete any file in these folders."
            }
            _ => self.gives,
        }
    }
}
