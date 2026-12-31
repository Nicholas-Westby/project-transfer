//! small_windows.rs for the sheets about commands and their runs, and for
//! what other computers ask of this one's user.

use super::proposals_low::cautioned;
use super::small_windows::{every_stop_seen, nothing_cut_off};
use super::small_windows_screens::Screen;
use crate::ui_support::compact::crowded;
use crate::ui_support::nested::deep;
use crate::ui_support::remote::{self, DESKTOP, LAPTOP};
use crate::ui_support::{chains, continuous, proposals, run_files, seed};
use project_transfer::core::{Approval, Given, Supplied, UiState};
use project_transfer::notifications::{Kind, Notification, Received};
use std::sync::Arc;
use uuid::Uuid;

/// A run to approve with a long value, and files.
fn approval(s: &mut UiState) {
    let p = &s.projects[0];
    let mut ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, &p.commands[0]);
    let long = "Moves the garden to the new server.\n".repeat(6);
    ask.supplied = vec![
        Supplied {
            name: "Notes".into(),
            given: Given::Value(long),
        },
        run_files::supplied("Plans", &run_files::release()),
    ];
    s.approvals.push(ask.into());
}

fn chain(s: &mut UiState) {
    chains::with_release(s, &[DESKTOP, LAPTOP]);
}

fn messages(s: &mut UiState) {
    let each = |n: u128| Received {
        id: Uuid::from_u128(400 + n),
        from: DESKTOP,
        name: "Desktop Swift Heron".into(),
        at_ms: seed::now_ms(),
        note: Notification {
            kind: Kind::Success,
            subject: format!("The build of garden-planner number {n} is done"),
            message: "Every check passed on the first try.\n".repeat(3),
        },
    };
    s.notifications = Arc::new((0..5).map(each).collect());
}

pub(super) const SCREENS: &[Screen] = &[
    Screen {
        name: "ten proposed items with every caution",
        set: cautioned,
        open: &[],
    },
    Screen {
        name: "a proposed command",
        set: proposals::new_one,
        open: &[],
    },
    Screen {
        name: "a proposed change",
        set: proposals::change_one,
        open: &[],
    },
    Screen {
        name: "proposed groups",
        set: proposals::groups,
        open: &[],
    },
    Screen {
        name: "a proposed change to a chain",
        set: |s| chains::proposed_change(s, &[LAPTOP]),
        open: &[],
    },
    Screen {
        name: "a run to approve",
        set: approval,
        open: &["Show input values and files"],
    },
    Screen {
        name: "a run to approve with a text and a picture open",
        set: approval,
        open: &[
            "Show input values and files",
            "View release-notes.md for Plans",
            "View login.png for Plans",
        ],
    },
    Screen {
        name: "Organize",
        set: crowded,
        open: &["Organize"],
    },
    Screen {
        name: "Organize with groups as deep as they go",
        set: deep,
        open: &["Organize"],
    },
    Screen {
        name: "project groups as deep as they go",
        set: deep,
        open: &["Work, project group", "Manage groups…", "Berlin (2)"],
    },
    Screen {
        name: "history",
        set: remote::history,
        open: &["History of Install git hooks"],
    },
    Screen {
        name: "what a run printed",
        set: remote::history,
        open: &["History of Install git hooks", "Show output for run 1*"],
    },
    Screen {
        name: "Edit chain",
        set: chain,
        open: &["Edit Release"],
    },
    Screen {
        name: "Run chain",
        set: chain,
        open: &["Run Release"],
    },
    Screen {
        name: "Add a continuous push",
        set: |_| (),
        open: &["Add command", "Built-in commands", "Continuous push"],
    },
    Screen {
        name: "Edit a continuous push",
        set: continuous::kept,
        open: &[
            "Edit Continuous push to Desktop Swift Heron",
            "Laptop Quiet Finch",
        ],
    },
    Screen {
        name: "Edit command",
        set: |s| remote::kept_for(s, &[DESKTOP, LAPTOP]),
        open: &["Edit Install git hooks"],
    },
    Screen {
        name: "Inbox",
        set: messages,
        open: &["Inbox. 5 waiting"],
    },
    Screen {
        name: "New project",
        set: |_| (),
        open: &["New project"],
    },
];

#[test]
fn no_sheet_is_cut_off_or_drawn_over_in_a_small_or_zoomed_window() {
    nothing_cut_off(SCREENS);
}

#[test]
fn every_stop_of_a_sheet_shows_in_the_smallest_window_zoomed() {
    every_stop_seen(SCREENS);
}
