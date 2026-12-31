//! What the window shows of the continuous pushes and pulls that are on, the
//! ones that other computers started too.

use crate::core::UiState;
use crate::model::{CommandId, Direction, InstanceId, ProjectId};
use std::time::Instant;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct Ongoing {
    /// Both computers know it by this.
    pub id: Uuid,
    /// The command here that it runs. None for one that the other computer
    /// started.
    pub command: Option<CommandId>,
    pub project: ProjectId,
    pub peer: InstanceId,
    /// As the computer that started it has it.
    pub direction: Direction,
    /// What went so far, a removal as one.
    pub files: u64,
    /// The passes that anything went in.
    pub passes: u64,
    /// When the last of those ended.
    pub last: Option<Instant>,
    pub now: OnNow,
    /// Files that differ and stay so, as the receiving computer changed
    /// them.
    pub left: u64,
    /// Files that couldn't go and are tried again.
    pub stuck: u64,
    /// The system doesn't tell of changes, so they are looked for.
    pub slow: bool,
}

/// What one is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnNow {
    /// Its first pass hasn't come to its end.
    Starting,
    /// All that could go went, and it waits for a change.
    Waiting,
    /// So many files go, which takes long enough to say so, and this much of
    /// their content went.
    Moving { files: u64, percent: Option<u8> },
    /// The other computer can't be reached.
    Offline,
    /// A transfer is open here, which goes first.
    GivesWay,
    /// Another one writes files, with no place in the window: one at a time
    /// does.
    Queues,
    /// A folder is left out for now, for the reason in its output: it isn't
    /// there, or its files are gone.
    Away,
    /// The last passes failed, for the reason in its output.
    Trouble,
}

impl Ongoing {
    /// Whether its user here started it.
    pub fn own(&self) -> bool {
        self.command.is_some()
    }

    /// Whether its files come to this computer.
    pub fn to_here(&self) -> bool {
        self.own() == (self.direction == Direction::Pull)
    }

    /// Whether its user has to look: it is on, and yet not all is in step.
    pub fn needs_a_look(&self) -> bool {
        let waits = matches!(self.now, OnNow::Offline | OnNow::Trouble | OnNow::Away);
        waits || self.left + self.stuck > 0
    }
}

impl UiState {
    /// Whether `command` is a continuous push or pull that waits for a
    /// change: nothing is lost where the app closes just then.
    pub(in crate::core) fn only_waits(&self, command: CommandId) -> bool {
        let mut on = self.continuous.iter();
        on.any(|o| o.command == Some(command) && !matches!(o.now, OnNow::Moving { .. }))
    }

    /// The one that `command` runs, while it is on.
    pub fn ongoing(&self, command: CommandId) -> Option<&Ongoing> {
        self.continuous.iter().find(|o| o.command == Some(command))
    }
}
