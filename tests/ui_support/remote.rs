//! States with remote commands, for the tests and screenshots: what the
//! seed's Desktop Swift Heron runs for this computer, and a command this
//! computer runs for others.

use project_transfer::commands::command_hash;
use project_transfer::core::{CommandRun, OutputLine, RunStatus, UiState};
use project_transfer::model::{Os, RemoteRuns};
use project_transfer::protocol::RemoteCommand;
use uuid::Uuid;

pub const DESKTOP: Uuid = Uuid::from_u128(2);
pub const LAPTOP: Uuid = Uuid::from_u128(3);
/// `API token`, in garden-planner, which is on this computer too.
pub const TOKEN: Uuid = Uuid::from_u128(60);
/// `Tail logs`, in a project that isn't on this computer.
pub const LOGS: Uuid = Uuid::from_u128(61);
/// The project `Tail logs` belongs to.
pub const OPS: Uuid = Uuid::from_u128(90);
/// The seed's "Fetch dependencies", which isn't running.
pub const DEPS: Uuid = Uuid::from_u128(31);
/// The seed's "Install git hooks".
pub const HOOKS: Uuid = Uuid::from_u128(30);

/// Desktop Swift Heron runs `API token`, with the text `token_line`, and
/// `Tail logs` for this computer.
pub fn offered(s: &mut UiState, token_line: &str) {
    let garden = &s.projects[0];
    let token = RemoteCommand {
        project: garden.id,
        project_name: garden.name.clone(),
        id: TOKEN,
        label: "API token".into(),
        line: token_line.into(),
        description: "Prints a token for the staging API.".into(),
        input_types: Vec::new(),
        os: Os::MacOs,
    };
    let logs = RemoteCommand {
        project: OPS,
        project_name: "ops".into(),
        id: LOGS,
        label: "Tail logs".into(),
        line: "tail -n 50 /var/log/app.log".into(),
        description: String::new(),
        input_types: Vec::new(),
        os: Os::MacOs,
    };
    s.remote_commands.insert(DESKTOP, vec![token, logs]);
}

/// A run of `API token` on Desktop Swift Heron that printed `lines`.
pub fn token_run(s: &mut UiState, lines: &[&str], status: RunStatus) {
    let lines = lines.iter().map(|t| OutputLine {
        stderr: false,
        text: t.to_string(),
    });
    let run = CommandRun {
        lines: lines.collect(),
        status,
        asked_by: None,
        waiting: false,
    };
    s.remote_runs.insert((DESKTOP, TOKEN), run);
}

/// This computer runs the seed's Fetch dependencies for `computers`.
pub fn kept_for(s: &mut UiState, computers: &[Uuid]) {
    keep(s, DEPS, computers);
}

/// And its Install git hooks.
pub fn kept_too(s: &mut UiState, computers: &[Uuid]) {
    keep(s, HOOKS, computers);
}

fn keep(s: &mut UiState, command: Uuid, computers: &[Uuid]) {
    let found = s.projects[0].commands.iter_mut().find(|c| c.id == command);
    let c = found.expect("the seed has the command");
    c.remote = Some(RemoteRuns {
        computers: computers.to_vec(),
        allowed_hash: command_hash(c),
    });
}
