//! States with remote commands, for the tests and screenshots: what the
//! seed's Desktop Swift Heron runs for this computer, and a command this
//! computer runs for others.

use project_transfer::commands::command_hash;
use project_transfer::core::{CommandRun, OutputLine, RunClock, RunStatus, UiState};
use project_transfer::model::{Os, RemoteRuns};
use project_transfer::protocol::RemoteCommand;
use std::time::Duration;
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
        gated: false,
        project: garden.id,
        project_name: garden.name.clone(),
        id: TOKEN,
        label: "API token".into(),
        line: token_line.into(),
        description: "Prints a token for the staging API.".into(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: None,
        app: None,
        chain: None,
    };
    let logs = RemoteCommand {
        gated: false,
        project: OPS,
        project_name: "ops".into(),
        id: LOGS,
        label: "Tail logs".into(),
        line: "tail -n 50 /var/log/app.log".into(),
        description: String::new(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: None,
        app: None,
        chain: None,
    };
    s.remote_commands.insert(DESKTOP, vec![token, logs]);
}

/// A run of `API token` on Desktop Swift Heron that printed `lines`.
pub fn token_run(s: &mut UiState, lines: &[&str], status: RunStatus) {
    let lines = lines.iter().map(|t| OutputLine::new(false, *t));
    let run = CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: lines.collect(),
        status,
        input: None,
        asked_by: None,
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: RunClock::at(Duration::from_millis(3_120)),
        state: None,
    };
    s.remote_runs
        .insert((DESKTOP, s.projects[0].id, TOKEN), run);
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
        with: None,
        stops_after: None,
        local: Default::default(),
        gated: false,
        computers: computers.to_vec(),
        allowed_hash: command_hash(c),
        builtin: None,
        texts: Vec::new(),
    });
}

/// `Pull files` as a computer keeps it, and as another is offered it.
pub const PULLS: Uuid = Uuid::from_u128(70);

/// This computer's garden-planner lets `computers` pull its files.
pub fn lets_pull(s: &mut UiState, computers: &[Uuid]) {
    let mut c = project_transfer::remote_commands::pull_files(computers, 5);
    c.id = PULLS;
    s.projects[0].commands.push(c);
}

/// What Desktop Swift Heron offers when it lets this computer pull the
/// files of `project`: the built-in command `builtin`.
pub fn pull_offer(project: Uuid, name: &str, builtin: &str) -> RemoteCommand {
    RemoteCommand {
        gated: false,
        project,
        project_name: name.into(),
        id: PULLS,
        label: "Pull files".into(),
        line: String::new(),
        // A host without a custom description sends these instructions
        // for older copies that show every offer as a script.
        description: "Copies this project's files from the computer that keeps them to this one. Update Project Transfer on this computer to use it.".into(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: Some(builtin.into()),
        app: None,
        chain: None,
    }
}

/// Desktop Swift Heron lets this computer pull garden-planner's files,
/// and neither push to it nor pull anything else.
pub fn pull_offered(s: &mut UiState) {
    s.peers[0].peer.granted = project_transfer::model::Permissions {
        may_push_to_me: false,
        may_pull_from_me: false,
    };
    let p = &s.projects[0];
    let c = pull_offer(p.id, &p.name, "pull_files");
    s.remote_commands.insert(DESKTOP, vec![c]);
}

/// Two runs of the seed's Install git hooks: one that failed, and a newer
/// one with more output than shows at once.
pub fn history(s: &mut UiState) {
    use project_transfer::core::{Outcome, PastRun};
    use project_transfer::model::groups::Row;
    let p = s.projects[0].id;
    for (n, source, version, code, millis) in [
        (0, "You", "v2.3.0", 1, 1_204),
        (1, "Requested by Desktop Swift Heron", "v2.3.1", 0, 325_400),
    ] {
        let mut run = PastRun::new(p, Row::Here(HOOKS), source.into());
        run.at_ms = 1_780_000_000_000 + n * 93000;
        run.clock = RunClock::at(Duration::from_millis(millis));
        run.parameter("INPUT_VERSION", version);
        run.parameter("INPUT_BRANCH", "main");
        let id = run.id;
        s.history.start(run);
        let mut print = |stderr: bool, text: &str| {
            s.history.print(id, &OutputLine::new(stderr, text), false);
        };
        print(false, &format!("Fetching hooks {version}"));
        if code == 0 {
            for hook in 1..=30 {
                print(false, &format!("Installed hook {hook} of 30"));
            }
            print(true, "warning: pre-push was there already");
            print(false, "All hooks are in place.");
        } else {
            print(true, &format!("error: there is no {version}"));
        }
        s.history.finish(id, Outcome::Exited(code));
    }
}
