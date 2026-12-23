//! A project with a command of every kind, some of them in groups, for the
//! compact view of the commands: this computer's own, one of them running,
//! a chain, built-in ones, and one that Desktop Swift Heron runs.

use super::remote::{DESKTOP, HOOKS, PULLS, TOKEN};
use super::{chains, remote};
use project_transfer::backup::Operation;
use project_transfer::core::UiState;
use project_transfer::model::CommandView;
use project_transfer::model::groups::{Group, Row};
use project_transfer::remote_commands::configuration;

/// The one Pull files, which says whose files go where although it is folded.
pub const PULL: &str =
    "Pull files · From this computer to Desktop Swift Heron, when that computer asks";

/// Everything the compact view of `every_kind` reads, top to bottom.
pub const LISTED: [&str; 9] = [
    "1 · Frequent commands",
    "Install git hooks. Running…",
    "API token · Desktop Swift Heron",
    "2 · Bot commands",
    PULL,
    "Ungrouped",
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
