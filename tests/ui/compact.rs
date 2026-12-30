//! The compact view of a list of commands: headings and names alone, and
//! names that open their command's row. What the pointer and the keyboard
//! do to them is in `compact_keys`, what a name says of a run in
//! `compact_runs`.

use super::chains::{click, enter};
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::compact::{LISTED, PULL, compact, every_kind};
use crate::ui_support::parts::grab_near;
use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::{FakeBackend, NoPicker, build, ui_harness};
use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, RunStatus, UiState};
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
/// bottom: what is between the line over it and the last transfer.
pub(super) fn listed(h: &H) -> Vec<String> {
    let all: Vec<(Role, String)> = nodes(h)
        .iter()
        .map(|n| (n.accesskit_node().role(), name(n)))
        .collect();
    let over = all.iter().rposition(|(_, n)| n == "Compact").unwrap();
    let rows = all[over + 1..].iter().take_while(|(_, n)| n != "Folders");
    let mut said: Vec<&(Role, String)> = rows
        .filter(|(role, n)| *role != Role::TextRun && !n.is_empty())
        .collect();
    // A heading that folds its group is read as the button in it.
    let folds: Vec<bool> = said
        .windows(2)
        .map(|two| two[0].0 == Role::Heading && two[1].1.starts_with(&two[0].1))
        .chain([false])
        .collect();
    let mut folds = folds.into_iter();
    said.retain(|_| !folds.next().unwrap());
    said.into_iter().map(|(_, n)| n.clone()).collect()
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
    assert_eq!(
        fake.actions()[1],
        Action::StopRemote(DESKTOP, run.project, TOKEN)
    );
    click(&mut h, "Install git hooks. Running…");
    click(&mut h, "Edit Install git hooks");
    h.get_by_label("Edit command");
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
    assert_eq!(listed(&h), [0, 2, 1, 3, 4, 5, 8, 7, 6].map(|n| LISTED[n]));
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
    // Choosing a name runs nothing, so it doesn't say so.
    let about = "Desktop Swift Heron keeps these commands and runs them there. They can only \
                 be changed on Desktop Swift Heron.";
    h.get_by_label(about);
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

/// Halfway down it would stand beside a line in the middle of the name.
#[test]
fn the_mark_of_a_name_on_several_lines_stands_beside_the_first() {
    let long = "Install the git hooks and check that each of them runs on this computer";
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        compact(s);
        s.projects[0].commands[0].label = long.into();
    });
    let mut h = build(fake, Box::new(NoPicker), [560.0, 1040.0], 1.0, true);
    h.run_ok();
    h.get_by_label(long).scroll_to_me();
    h.run_ok();
    let name = at(&h, long);
    let third = vec2(9.0, name.height() / 3.0);
    let marks = (0..3).map(|n| {
        let from = name.min + vec2(8.0, n as f32 * third.y);
        let beside = Rect::from_min_size(from, third);
        let drawn = grab_near(&mut h, beside);
        drawn.standing_out(beside, 1.0, drawn.commonest(beside, 1.0))
    });
    let marks: Vec<_> = marks.collect();
    assert!(
        name.height() > 50.0 && marks[0] > 0 && marks[1..] == [0, 0],
        "{marks:?} beside the thirds of {name:?}"
    );
}

/// With nothing to show compactly there is no box.
#[test]
fn a_project_without_commands_has_no_box() {
    let (_, h) = window(|s| s.projects[0].commands.clear());
    h.get_by_label("Add command");
    assert!(h.query_by_label("Compact").is_none());
}
