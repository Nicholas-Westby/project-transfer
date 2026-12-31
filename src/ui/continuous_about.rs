//! What the window says of a Continuous push or pull, the command: in its
//! row, in the sheet that sets it, before it is deleted, and to those who
//! look for it.

use crate::core::{Ongoing, UiState};
use crate::model::{CommandId, Direction, ProjectId};
use crate::remote_commands::{Between, Continuous, Stops};

/// Both of them, for Help and Find, and what else people call them.
pub(super) const BOTH: &str = "Continuous push and pull";
pub(super) const ALSO: &str = "live sync auto automatic automatically watch mirror keep in sync as \
    i type save real time realtime background always on ongoing repeat both ways two way two-way";
/// For a command that has no computer to work with.
pub(super) const NOBODY: &str = "No computer is chosen for it. Choose Edit to pick one.";

/// Between which computers the command goes, and which way: "From this
/// computer to Laptop". None while no computer is chosen for it.
pub(super) fn ends(s: &UiState, on: Continuous) -> Option<String> {
    let peer = &s.peer(on.with?)?.peer.name;
    Some(Between::of(on.kind(), true)?.said(peer))
}

/// When files go: "as files change here".
pub(super) fn when(direction: Direction) -> &'static str {
    match direction {
        Direction::Push => "as files change here",
        Direction::Pull => "as files change there",
    }
}

/// Its name with its computer, as a project can have one for each:
/// "Continuous push to Laptop".
pub(super) fn named(s: &UiState, on: Continuous) -> String {
    let peer = on.with.and_then(|id| s.peer(id)).map(|p| &p.peer.name);
    match (peer, on.direction) {
        (None, _) => on.label().into(),
        (Some(peer), Direction::Push) => format!("{} to {peer}", on.label()),
        (Some(peer), Direction::Pull) => format!("{} from {peer}", on.label()),
    }
}

/// The command that keeps `on` going, by its name with its computer.
pub(super) fn command(s: &UiState, on: &Ongoing) -> String {
    let set = Continuous {
        direction: on.direction,
        with: Some(on.peer),
        stops: Stops::default(),
    };
    named(s, set)
}

/// When it ends, in a sentence.
pub(super) fn stops(when: Stops) -> String {
    match when.time() {
        Some(time) => format!("Stops after {time} without a change."),
        None => "Goes on until you stop it.".into(),
    }
}

/// What it does and what it leaves alone.
pub(super) fn does(direction: Direction) -> [&'static str; 2] {
    match direction {
        Direction::Push => [
            "Once you run it, what you save or remove here goes there a moment later. It \
             never starts by itself.",
            "A file that the other computer changed stays as it is on both. Commands and the \
             description don't go.",
        ],
        Direction::Pull => [
            "Once you run it, what is saved or removed there comes here a moment later. It \
             never starts by itself.",
            "A file that this computer changed stays as it is on both. Commands and the \
             description don't come.",
        ],
    }
}

/// What deleting its command does, before that is done.
pub(super) fn deletion(s: &UiState, command: CommandId) -> String {
    let on = match s.ongoing(command) {
        Some(_) => "It is on just now, and stops. ",
        None => "",
    };
    format!(
        "{on}The files stay as they are on both computers. You can add it again from Add command."
    )
}

/// What deleting `project` stops, if anything.
pub(super) fn project_deletion(s: &UiState, project: ProjectId) -> Option<String> {
    let on = s.continuous.iter().filter(|o| o.project == project);
    Some(match on.count() {
        0 => return None,
        1 => "A continuous transfer of it is on just now, and stops.".into(),
        n => format!("{n} continuous transfers of it are on just now, and stop."),
    })
}

#[cfg(test)]
#[path = "continuous_about_tests.rs"]
mod tests;
