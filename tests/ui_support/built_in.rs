//! The built-in commands that go between two computers, all four, and
//! Environment: kept here for paired computers, and offered here by Desktop
//! Swift Heron.

use super::remote::DESKTOP;
use project_transfer::core::{CommandRun, OutputLine, RunStatus, UiState};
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

/// Environment as it is kept here.
pub const ENVIRONMENT: Uuid = Uuid::from_u128(71);

/// garden-planner has Environment here, for `computers`, and Desktop
/// Swift Heron offers its own to this one.
pub fn environment(s: &mut UiState, computers: &[Uuid]) {
    let mut theirs = s.projects[0].clone();
    theirs.commands = vec![remote_commands::environment(&[s.me.id], 5)];
    let all = remote_commands::offered(&[theirs], s.me.id);
    s.remote_commands.insert(DESKTOP, all);
    let mut c = remote_commands::environment(computers, 5);
    c.id = ENVIRONMENT;
    s.projects[0].commands.push(c);
}

/// What a run of it prints, on a Mac.
pub const REPORT: [&str; 18] = [
    "System",
    "  Project Transfer: 1.0.200",
    "  OS: macOS 27.1, build 26B102",
    "  Architecture: arm64",
    "  Processor: Apple M4 Pro, 14 cores",
    "  Memory: 48 GB, 21 GB free",
    "Shells",
    "  Commands run in: zsh 5.9, as a login shell",
    "  Also there: bash 3.2.57, dash, sh",
    "Volumes",
    "  Macintosh HD: APFS, 994 GB, 412 GB free, holds the current folder",
    "Tools",
    "  Git: 2.51.0",
    "  Node: 24.9.0",
    "  Bun: 1.3.14",
    "  Rust: 1.99.0 for aarch64-apple-darwin",
    "  Xcode: 27.0",
    "Not found: Deno, Go, Java, .NET SDK",
];

/// A run of the one kept here that ended well.
pub fn environment_ran(s: &mut UiState) {
    let mut run = CommandRun::started(None);
    run.lines = REPORT.iter().map(|t| OutputLine::new(false, *t)).collect();
    run.status = RunStatus::Exited(Some(0));
    s.command_runs.insert(ENVIRONMENT, run);
}
