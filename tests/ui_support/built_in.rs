//! The built-in commands that go between two computers, all four: kept here
//! for paired computers, and offered here by Desktop Swift Heron.

use super::remote::DESKTOP;
use project_transfer::core::UiState;
use project_transfer::model::Command;
use project_transfer::remote_commands::{
    self, compare_project, pull_files, push_files, transfer_status,
};
use uuid::Uuid;

const ALL: [fn(&[Uuid], i64) -> Command; 4] =
    [pull_files, push_files, compare_project, transfer_status];

/// garden-planner has all four, for `computers`.
pub fn kept_for(s: &mut UiState, computers: &[Uuid], gated: bool) {
    for make in ALL {
        let mut c = make(computers, 5);
        c.remote.as_mut().unwrap().gated = gated;
        s.projects[0].commands.push(c);
    }
}

/// Desktop Swift Heron has all four, of its garden-planner, for this
/// computer: what the app there would send of them.
pub fn offered(s: &mut UiState) {
    let mut theirs = s.projects[0].clone();
    theirs.commands = ALL.iter().map(|make| make(&[s.me.id], 5)).collect();
    let all = remote_commands::offered(&[theirs], s.me.id);
    s.remote_commands.insert(DESKTOP, all);
}
