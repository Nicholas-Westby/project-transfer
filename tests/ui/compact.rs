//! The compact view of a list of commands: headings and names alone, and
//! names that open their command's row. What the pointer and the keyboard
//! do to them is in `compact_keys`.

use super::chains::{click, enter};
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::compact::{LISTED, PULL, compact, every_kind};
use crate::ui_support::remote::{self, DESKTOP, HOOKS, TOKEN};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, CommandRun, RunStatus, UiState};
use project_transfer::model::CommandView;
use project_transfer::ui::App;
use std::sync::Arc;

pub(super) type H = Harness<'static, App>;

pub(super) fn window(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let h = ui_harness(fake.clone());
    (fake, h)
}

/// Everything a person reads in the project's list of commands, top to
/// bottom: what is between the buttons over it and the last transfer.
pub(super) fn listed(h: &H) -> Vec<String> {
    let all: Vec<(Role, String)> = nodes(h)
        .iter()
        .map(|n| (n.accesskit_node().role(), name(n)))
        .collect();
    let over = all.iter().position(|(_, n)| n == "Add command").unwrap();
    all[over + 1..]
        .iter()
        .take_while(|(_, n)| !n.starts_with("Last pushed"))
        .filter(|(role, n)| *role != Role::TextRun && !n.is_empty())
        .map(|(_, n)| n.clone())
        .collect()
}

pub(super) fn at(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// Whether the name `label` says its command's row is open.
pub(super) fn is_open(h: &H, label: &str) -> bool {
    let n = h.get_by_role_and_label(Role::Button, label);
    let open = n.accesskit_node().data().is_expanded();
    open.unwrap_or_else(|| panic!("{label} doesn't say whether it is open"))
}

/// Chooses the name `label`.
fn choose(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    h.run_ok();
}

#[test]
fn the_box_over_the_list_turns_the_compact_view_on_and_off() {
    let (fake, mut h) = window(every_kind);
    h.get_by_label("Run Fetch dependencies");
    click(&mut h, "Compact");
    assert_eq!(
        fake.actions(),
        [Action::SetCommandView(CommandView::Compact)]
    );
    fake.update(|s| s.me.command_view = CommandView::Compact);
    h.run_ok();
    assert!(h.query_by_label("Run Fetch dependencies").is_none());
    click(&mut h, "Compact");
    assert_eq!(
        fake.actions()[1..],
        [Action::SetCommandView(CommandView::Full)]
    );
}

/// No script, description, badge, button or output of any command.
#[test]
fn the_compact_view_is_headings_and_names_and_nothing_else() {
    let (fake, h) = window(compact);
    assert_eq!(listed(&h), LISTED);
    for closed in [PULL, "Fetch dependencies", "Backup"] {
        assert!(!is_open(&h, closed), "{closed}");
    }
    assert!(fake.actions().is_empty());
}

#[test]
fn choosing_a_name_opens_its_row_under_it_and_choosing_it_again_folds_it() {
    let (fake, mut h) = window(compact);
    // Not how wide: the page may get a scroll bar beside it.
    let places = |h: &H| {
        let place = |n: &&str| (at(h, n).min, at(h, n).height());
        LISTED[..8].iter().map(place).collect::<Vec<_>>()
    };
    let before = places(&h);
    click(&mut h, "Fetch dependencies");
    assert!(is_open(&h, "Fetch dependencies"));
    // What was chosen, and all above it, stays where it was.
    assert_eq!(places(&h), before);
    h.get_by_label("make deps");
    h.get_by_label("Installs the packages the app needs.");
    h.get_by_label("Edit Fetch dependencies");
    let row = at(&h, "Run Fetch dependencies");
    assert!(row.top() >= at(&h, "Fetch dependencies").bottom());
    assert!(row.bottom() <= at(&h, "Backup").top());
    // Under the words of the name, not under its mark.
    assert!(row.left() > at(&h, "Fetch dependencies").left() + 8.0);
    // Another one opens beside it, so nothing chosen before moves. Its row
    // has the same name as text.
    choose(&mut h, PULL);
    h.get_by_label("Edit Pull files");
    h.get_by_label("Edit Fetch dependencies");
    choose(&mut h, "Fetch dependencies");
    choose(&mut h, PULL);
    assert_eq!(listed(&h), LISTED);
    assert!(fake.actions().is_empty());
}

#[test]
fn an_opened_row_works_as_it_does_in_the_full_view() {
    let (fake, mut h) = window(compact);
    click(&mut h, "API token · Desktop Swift Heron");
    click(&mut h, "Run API token");
    let [Action::RunRemote { peer, run, .. }] = &fake.actions()[..] else {
        panic!("{:?}", fake.actions());
    };
    assert_eq!((*peer, run.command), (DESKTOP, TOKEN));
    fake.update(|s| remote::token_run(s, &["tok_live"], RunStatus::Running));
    h.run_ok();
    h.get_by_label("tok_live");
    click(&mut h, "Stop API token");
    assert_eq!(fake.actions()[1], Action::StopRemote(DESKTOP, TOKEN));
    click(&mut h, "Install git hooks. Running…");
    click(&mut h, "Edit Install git hooks");
    h.get_by_label("Edit command");
}

#[test]
fn a_folded_command_says_that_it_runs_until_it_ends() {
    let (fake, mut h) = window(compact);
    let mut says = |set: &dyn Fn(&mut UiState), words: &str| {
        fake.update(set);
        h.run_ok();
        h.get_by_label(words);
    };
    let hooks =
        |f: fn(&mut CommandRun)| move |s: &mut UiState| f(s.command_runs.get_mut(&HOOKS).unwrap());
    says(
        &hooks(|r| r.asked_by = Some("Laptop Quiet Finch".into())),
        "Install git hooks. Running for Laptop Quiet Finch…",
    );
    // What it copies and which step it is at change all the time: the
    // names under it would move with them.
    says(
        &hooks(|r| (r.asked_by, r.at) = (None, Some("Running 2.1 Build · try 3".into()))),
        "Install git hooks. Running…",
    );
    says(
        &hooks(|r| r.sending = Some((1, 4_200_000))),
        "Install git hooks. Copying files…",
    );
    says(
        &hooks(|r| r.status = RunStatus::Exited(Some(1))),
        "Install git hooks",
    );
    let token = |f: fn(&mut CommandRun)| {
        move |s: &mut UiState| {
            remote::token_run(s, &["tok_live"], RunStatus::Running);
            f(s.remote_runs.get_mut(&(DESKTOP, TOKEN)).unwrap());
        }
    };
    const TOKENS: &str = "API token · Desktop Swift Heron";
    says(&token(|_| ()), &format!("{TOKENS}. Running…"));
    says(
        &token(|r| r.waiting = true),
        &format!("{TOKENS}. Waiting to start…"),
    );
    says(
        &token(|r| (r.waiting, r.gated) = (true, true)),
        &format!("{TOKENS}. Waiting for approval…"),
    );
    says(
        &token(|r| (r.waiting, r.sending) = (true, Some((1, 2)))),
        &format!("{TOKENS}. Sending files…"),
    );
}

#[test]
fn search_and_sorting_work_the_same_in_the_compact_view() {
    let (fake, mut h) = window(compact);
    // Its description has the word, which doesn't show here.
    enter(&mut h, "Search commands", "staging");
    h.get_by_label("Showing 1 of 6 commands");
    assert_eq!(
        listed(&h),
        [
            "Showing 1 of 6 commands",
            "1 · Frequent commands",
            "API token · Desktop Swift Heron"
        ]
    );
    enter(&mut h, "Search commands", "bot");
    assert_eq!(
        listed(&h),
        ["Showing 1 of 6 commands", "2 · Bot commands", PULL]
    );
    click(&mut h, "Clear search commands");
    fake.update(|s| {
        for order in s.me.command_order.values_mut() {
            order.alphabetical = true;
        }
    });
    h.run_ok();
    assert_eq!(
        listed(&h),
        [
            "1 · Frequent commands",
            "API token · Desktop Swift Heron",
            "Install git hooks. Running…",
            "2 · Bot commands",
            PULL,
            "Ungrouped",
            "Backup",
            "Fetch dependencies",
            "Prepare workspace",
        ]
    );
}

#[test]
fn switching_the_view_folds_what_was_open() {
    let (fake, mut h) = window(compact);
    click(&mut h, "Fetch dependencies");
    click(&mut h, "Compact");
    fake.update(|s| s.me.command_view = CommandView::Full);
    h.run_ok();
    click(&mut h, "Compact");
    fake.update(|s| s.me.command_view = CommandView::Compact);
    h.run_ok();
    assert_eq!(listed(&h), LISTED);
}

#[test]
fn a_computers_list_of_commands_has_the_same_box_and_view() {
    let (fake, mut h) = window(|s| {
        every_kind(s);
        remote::token_run(s, &["tok_live"], RunStatus::Running);
    });
    click(&mut h, "2 remote commands");
    h.get_by_label("Run Tail logs in ops");
    click(&mut h, "Compact");
    assert_eq!(
        fake.actions(),
        [Action::SetCommandView(CommandView::Compact)]
    );
    fake.update(|s| s.me.command_view = CommandView::Compact);
    h.run_ok();
    for gone in ["Run Tail logs in ops", "Run API token in garden-planner"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    h.get_by_label("API token in garden-planner. Running…");
    // The same command's name in the project's own list stays folded.
    click(&mut h, "Tail logs in ops");
    h.get_by_label("Run Tail logs in ops");
    click(&mut h, "API token in garden-planner. Running…");
    assert!(!is_open(&h, "API token · Desktop Swift Heron. Running…"));
    enter(&mut h, "Search remote commands", "ops");
    h.get_by_label("Showing 1 of 2 commands");
    h.get_by_label("Tail logs in ops");
    assert!(
        h.query_by_label("API token in garden-planner. Running…")
            .is_none()
    );
    assert_eq!(fake.actions().len(), 1);
}

/// With nothing to show compactly there is no box.
#[test]
fn a_project_without_commands_has_no_box() {
    let (_, h) = window(|s| s.projects[0].commands.clear());
    h.get_by_label("Add command");
    assert!(h.query_by_label("Compact").is_none());
}
