//! A project with a command of every kind, some of them in groups, for the
//! compact view of the commands: this computer's own, one of them running,
//! a chain, built-in ones, and one that Desktop Swift Heron runs.

use super::remote::{DEPS, DESKTOP, HOOKS, PULLS, TOKEN};
use super::{chains, continuous, remote};
use project_transfer::backup::Operation;
use project_transfer::core::{CommandRun, RunStatus, UiState};
use project_transfer::model::CommandView;
use project_transfer::model::groups::{Group, Row};
use project_transfer::remote_commands::configuration;
use uuid::Uuid;

/// The one Pull files, which says whose files go where although it is folded.
pub const PULL: &str =
    "Pull files · From this computer to Desktop Swift Heron, when that computer asks";

/// Everything the compact view of `every_kind` reads, top to bottom.
pub const LISTED: [&str; 9] = [
    "1 · Frequent commands, 2 commands, 1 running",
    "Install git hooks. Running…",
    "API token · Desktop Swift Heron",
    "2 · Bot commands, 1 command",
    PULL,
    "Ungrouped, 3 commands",
    "Prepare workspace",
    "Fetch dependencies",
    "Backup",
];

pub fn every_kind(s: &mut UiState) {
    remote::offered(s, "./scripts/token.sh");
    chains::with_plain(s);
    s.projects[0]
        .commands
        .push(configuration(Operation::Backup, 0));
    remote::lets_pull(s, &[DESKTOP]);
    let order = s.me.command_order.entry(s.projects[0].id).or_default();
    let group = |color, name: &str, rows| Group {
        name: name.into(),
        color,
        rows,
        ..Group::default()
    };
    order.groups = vec![
        group(
            0,
            "Frequent commands",
            vec![Row::Here(HOOKS), Row::There(DESKTOP, TOKEN)],
        ),
        group(1, "Bot commands", vec![Row::Here(PULLS)]),
    ];
}

/// `every_kind`, in the compact view.
pub fn compact(s: &mut UiState) {
    every_kind(s);
    s.me.command_view = CommandView::Compact;
}

/// Runs for `compact` that ended in each way: a failure here, one that went
/// well for another computer, a stop, and a failure on that computer.
pub fn ended(s: &mut UiState) {
    let run = |status, asked_by: Option<&str>| {
        let mut run = CommandRun::started(None);
        run.status = status;
        run.asked_by = asked_by.map(Into::into);
        run
    };
    let plain = s.projects[0]
        .commands
        .iter()
        .find(|c| c.label == "Prepare workspace");
    let stopped = plain.expect("the chain").id;
    s.command_runs.extend([
        (HOOKS, run(RunStatus::Exited(Some(3)), None)),
        (
            DEPS,
            run(RunStatus::Exited(Some(0)), Some("Laptop Quiet Finch")),
        ),
        (stopped, run(RunStatus::Exited(None), None)),
    ]);
    remote::token_run(s, &["tok_live"], RunStatus::Exited(Some(1)));
}

/// `every_kind`, with rows that hold much for a narrow list: a long name,
/// badges that name a computer, and all there is to do with a command that
/// runs and ran before.
pub fn crowded(s: &mut UiState) {
    every_kind(s);
    continuous::kept(s);
    remote::kept_for(s, &[DESKTOP]);
    remote::kept_too(s, &[DESKTOP]);
    remote::history(s);
    let commands = &mut s.projects[0].commands;
    let kept = commands.iter().find(|c| c.id == HOOKS);
    let mut names = kept.expect("the seed has it").clone();
    names.id = Uuid::from_u128(71);
    names.label = "Café crème and names".into();
    names.line = "printf '%s\\n' \"Café crème\" >> names.txt".into();
    names.remote = None;
    commands.push(names);
}
