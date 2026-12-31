//! What has the keyboard keeps it while other things on the page come and
//! go: the other computer leaves, a run prints, a message arrives. egui
//! counts what was drawn before a control into its id, and drops the
//! keyboard off one whose id is new.

use super::chains::click;
use super::compact::H;
use crate::ui_support::a11y::{focused_name, name, nodes, takes_focus};
use crate::ui_support::continuous::{theirs, turn_on};
use crate::ui_support::remote::{self, DESKTOP, HOOKS, LAPTOP};
use crate::ui_support::{FakeBackend, open_computers, seed, ui_harness};
use egui_kittest::kittest::NodeT;
use project_transfer::core::{ActivityKind, ActivityLine, CommandRun, OutputLine, PastRun};
use project_transfer::core::{RunStatus, UiState, UpdateState};
use project_transfer::discovery::Discovered;
use project_transfer::model::Direction;
use project_transfer::model::groups::Row;
use project_transfer::notifications::{Kind, Notification, Received};
use std::collections::HashSet;
use std::sync::Arc;
use uuid::Uuid;

/// What can happen while someone is on a control, and whether it has.
pub(super) type Happens = (&'static str, fn(&mut UiState, bool));

pub(super) const LEAVES: Happens = ("the other computer leaves", |s, on| {
    s.peers[0].online = !on;
});
const TAKES_BACK: Happens = ("it takes back its leave to push", |s, on| {
    s.peers[0].peer.granted.may_push_to_me = !on;
});
pub(super) const RUNS: Happens = ("it runs a command here", |s, on| {
    hooks_run(s, on.then_some(RunStatus::Exited(Some(0))));
});
/// Stop is in the row of a command while it runs.
const STARTS: Happens = ("it starts a command here, or that ends", |s, on| {
    hooks_run(s, on.then_some(RunStatus::Running));
});
/// History is in the row of a command that ran.
const FIRST_RUN: Happens = ("a command runs for the first time", |s, on| {
    s.history = Default::default();
    if on {
        let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
        s.history.start(run);
    }
});
const ANOTHER_RUN: Happens = ("a run joins the history", |s, _| {
    let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
    let id = run.id;
    s.history.start(run);
    s.history.print(id, &OutputLine::new(false, "done"), false);
});
pub(super) const MESSAGE: Happens = ("a message arrives", |s, _| {
    let item = Received {
        id: Uuid::new_v4(),
        from: DESKTOP,
        name: "Desktop Swift Heron".into(),
        at_ms: seed::now_ms(),
        note: Notification {
            kind: Kind::Info,
            subject: "Build".into(),
            message: "Passed".into(),
        },
    };
    Arc::make_mut(&mut s.notifications).insert(0, item);
});
const FOUND: Happens = ("a computer is found on the network", |s, on| {
    s.discovered.retain(|d| d.id != Uuid::from_u128(5));
    if on {
        let first = Discovered {
            id: Uuid::from_u128(5),
            name: "Attic Calm Newt".into(),
            addrs: vec!["192.168.1.41:47820".parse().unwrap()],
            version: 1,
            via: None,
        };
        s.discovered.insert(0, first);
    }
});
pub(super) const PAIRS: Happens = ("another computer is paired", |s, on| {
    s.peers.retain(|p| p.peer.id != Uuid::from_u128(5));
    if on {
        let mut p = s.peers[0].clone();
        (p.peer.id, p.peer.name) = (Uuid::from_u128(5), "Attic Calm Newt".into());
        s.peers.insert(0, p);
    }
});
const UPDATE: Happens = ("an update is on offer", |s, on| {
    s.update = match on {
        true => UpdateState::Available("9.9.9".into()),
        false => UpdateState::Off,
    };
});
const ACTIVITY: Happens = ("something is logged", |s, _| {
    s.activity.push(ActivityLine {
        at_ms: seed::now_ms(),
        text: "Desktop Swift Heron ran a command".into(),
        kind: ActivityKind::Info,
    });
});
pub(super) const PROJECT: Happens = ("a project comes with a transfer", |s, on| {
    s.projects.retain(|p| p.id != Uuid::from_u128(6));
    if on {
        let mut first = s.projects[0].clone();
        (first.id, first.name) = (Uuid::from_u128(6), "allotment".into());
        s.projects.insert(0, first);
    }
});
const FOLDER: Happens = ("a folder comes with a transfer", |s, on| {
    let project = { s.projects.iter_mut() }.find(|p| p.id != Uuid::from_u128(6));
    let folders = &mut project.unwrap().folders;
    folders.retain(|f| f.id != Uuid::from_u128(7));
    if on {
        let mut last = folders[0].clone();
        (last.id, last.name) = (Uuid::from_u128(7), "drawings".into());
        folders.push(last);
    }
});
const NO_TOURS: Happens = ("the tours are hidden", |s, on| s.me.hide_tours = on);
/// A bar comes over all of the page, and goes again.
pub(super) const CONTINUOUS: Happens = ("a continuous push comes on", |s, on| {
    s.continuous.clear();
    if on {
        let on = theirs(s, 0, Direction::Push);
        turn_on(s, on);
    }
});
const OFFERS: Happens = ("the other computer offers commands", |s, on| {
    s.remote_commands.clear();
    if on {
        remote::offered(s, "op read token");
    }
});

/// Desktop Swift Heron has Install git hooks run here, which stands so.
fn hooks_run(s: &mut UiState, status: Option<RunStatus>) {
    s.command_runs.retain(|id, _| *id != HOOKS);
    let Some(status) = status else {
        return;
    };
    let run = CommandRun {
        id: Uuid::from_u128(77),
        lines: vec![OutputLine::new(false, "done")],
        status,
        input: None,
        asked_by: Some("Desktop Swift Heron".into()),
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: Default::default(),
        state: None,
    };
    s.command_runs.insert(HOOKS, run);
}

/// Whether what `h` shows can be told apart by the name `of` alone.
pub(super) fn once(h: &H, of: &str) -> bool {
    nodes(h).iter().filter(|n| name(n) == of).count() == 1
}

pub(super) fn there(h: &H, of: &str) -> bool {
    let mut all = nodes(h).into_iter();
    all.any(|n| name(&n) == of && takes_focus(&n) && !n.accesskit_node().is_disabled())
}

/// The controls that `event` takes the keyboard off, on what `open` opens.
fn lost(
    event: Happens,
    set: fn(&mut UiState),
    open: fn(&mut H),
    all: &mut HashSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for first in [false, true] {
        let fake = FakeBackend::seeded();
        let mut so = first;
        fake.update(|s| {
            set(s);
            event.1(s, so);
        });
        let mut h = ui_harness(fake.clone());
        open(&mut h);
        let names: Vec<_> = nodes(&h)
            .iter()
            .filter(|n| takes_focus(n))
            .map(name)
            .collect();
        for of in names {
            if of.is_empty() || !once(&h, &of) || !there(&h, &of) {
                continue;
            }
            on(&mut h, &of);
            // One that the sheet on top covers.
            if focused_name(&h) != of {
                continue;
            }
            all.insert(of.clone());
            so = !so;
            fake.update(|s| event.1(s, so));
            h.run_ok();
            let now = focused_name(&h);
            if there(&h, &of) && now != of {
                out.push(format!("{}: {of} -> {now:?}", event.0));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub(super) fn sweep(events: &[Happens], set: fn(&mut UiState), open: fn(&mut H), least: usize) {
    let mut all = HashSet::new();
    let lost: Vec<_> = { events.iter() }
        .flat_map(|e| lost(*e, set, open, &mut all))
        .collect();
    assert!(all.len() >= least, "only {} controls: {all:?}", all.len());
    assert!(lost.is_empty(), "{} lost:\n{}", lost.len(), lost.join("\n"));
}

pub(super) fn page(s: &mut UiState) {
    remote::kept_for(s, &[DESKTOP]);
    remote::history(s);
}

#[test]
fn on_the_project_page() {
    let events = [
        LEAVES,
        TAKES_BACK,
        RUNS,
        STARTS,
        ANOTHER_RUN,
        FIRST_RUN,
        MESSAGE,
        PAIRS,
        UPDATE,
        ACTIVITY,
        OFFERS,
        PROJECT,
        FOLDER,
        NO_TOURS,
        CONTINUOUS,
    ];
    sweep(&events, page, |_| (), 25);
}

#[test]
fn on_the_project_page_with_the_compact_view() {
    let set = |s: &mut UiState| {
        page(s);
        s.me.command_view = project_transfer::model::CommandView::Compact;
    };
    sweep(&[LEAVES, RUNS, STARTS, FIRST_RUN, OFFERS], set, |_| (), 20);
}

#[test]
fn among_the_computers() {
    sweep(&[LEAVES, FOUND, PAIRS], |_| (), open_computers, 8);
}

#[test]
fn in_the_history_of_a_command() {
    let open = |h: &mut H| click(h, "History of Install git hooks");
    sweep(&[ANOTHER_RUN, RUNS], page, open, 5);
}

#[test]
fn among_the_remote_commands() {
    let set = |s: &mut UiState| {
        remote::offered(s, "op read token");
        remote::token_run(s, &["one"], RunStatus::Exited(Some(0)));
    };
    let run: Happens = ("a run there ends", |s, on| {
        s.remote_runs.clear();
        if on {
            remote::token_run(s, &["one"], RunStatus::Exited(Some(0)));
        }
    });
    let events = [run, THERE_STARTS, LEAVES];
    sweep(&events, set, |h| click(h, "2 remote commands"), 4);
}

/// A program on this computer can have the other one run it.
const THERE_STARTS: Happens = ("a command there starts, or ends", |s, on| {
    s.remote_runs.clear();
    if on {
        remote::token_run(s, &["one"], RunStatus::Running);
    }
});

#[test]
fn on_the_row_of_a_command_there() {
    let set = |s: &mut UiState| {
        remote::offered(s, "op read token");
        let row = Row::There(DESKTOP, remote::TOKEN);
        let run = PastRun::new(s.projects[0].id, row, "You".into());
        s.history.start(run);
    };
    sweep(&[THERE_STARTS], set, |_| (), 20);
}

#[test]
fn in_the_editor_of_a_command() {
    let set = |s: &mut UiState| remote::kept_for(s, &[DESKTOP, LAPTOP]);
    let open = |h: &mut H| click(h, "Edit Fetch dependencies");
    sweep(&[PAIRS, LEAVES, RUNS], set, open, 6);
}

/// Puts the keyboard on the control called `of`.
pub(super) fn on(h: &mut H, of: &str) {
    let found = nodes(h).into_iter().find(|n| name(n) == of);
    found.unwrap_or_else(|| panic!("no {of}")).focus();
    h.run_ok();
}
