//! The sheet that shows what a paired computer proposed: each item in
//! full, the other computer's words in frames of their own, what hides
//! shown as what it is, a change as before and after in words and signs,
//! ten items in one sheet with Accept all after them, and a proposal that
//! waits behind another sheet and can be put off. The keys are in
//! proposals_keys.rs.

use crate::ui_support::a11y::{dialogs, in_dialog};
use crate::ui_support::proposals::{self, DEPLOY_AFTER, HIDDEN, PADDED, TEN};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::proposals::{Decision, What, shown};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type H = Harness<'static, App>;

pub(super) fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(set);
    fake
}

/// How many nodes named `label` the sheet titled `title` holds: the
/// window under it may show the same.
fn in_sheet(h: &H, title: &str, label: &str) -> usize {
    let all = h.get_all_by_label(label);
    all.filter(|n| in_dialog(n, title)).count()
}

/// The label that shows `text`, apart from the group it names.
fn label(h: &H, text: &str) {
    h.get(By::new().role(Role::Label).label(text));
}

/// Lets a second go by, after which an Accept takes a click.
pub(super) fn settle(h: &mut H) {
    h.run_steps(5);
    h.run_ok();
}

#[test]
fn a_new_command_shows_in_full_and_the_other_computers_words_in_frames() {
    let h = ui_harness(with(proposals::new_one));
    h.get_by_label("Desktop Swift Heron proposes a new command: Tag release");
    h.get_by_label("New command: Tag release in garden-planner");
    label(&h, "Reason from Desktop Swift Heron");
    h.get_by_label("For the release script, so it can tag without a login here.");
    label(&h, "Description from Desktop Swift Heron");
    h.get_by_label("Tags the release and pushes the tag.");
    h.get_by_label("Project: garden-planner");
    h.get_by_label("Command text, 2 lines");
    h.get_by_label("Line 1: git tag \"v$INPUT_VERSION\"");
    h.get_by_label("Line 2: git push origin \"v$INPUT_VERSION\"");
    h.get_by_label_contains("Inputs, INPUT_VERSION: One line of text, required. Text on one");
    h.get_by_label("Runs in: /Users/jdoe/Dev/garden-planner/app");
    h.get_by_label("Runs for: Desktop Swift Heron");
    // Also that it has none, or its user would have to open Revise for it.
    h.get_by_label("Rate limit: none");
    h.get_by_label_contains(
        "As proposed, this command runs on this computer whenever Desktop Swift Heron",
    );
    // It may push here, so it can change what the command does.
    h.get_by_label_contains("Desktop Swift Heron may push to this computer");
}

#[test]
fn a_change_shows_before_and_after_in_words_and_signs() {
    let fake = with(proposals::change_one);
    let h = ui_harness(fake.clone());
    h.get_by_label("Desktop Swift Heron proposes a change to Deploy preview");
    h.get_by_label("Change to Deploy preview in garden-planner");
    h.get_by_label("Name: changed");
    label(&h, "Reason from Desktop Swift Heron");
    h.get_by_label("The checklist asks for a release build, and for a wait until it is up.");
    h.get_by_label("Rate limit: none");
    h.get_by_label("Before: Deploy preview");
    h.get_by_label("After: Deploy staging");
    h.get_by_label("Command text: changed, 3 lines before and 3 lines after");
    h.get_by_label("Removed: ./scripts/build.sh");
    h.get_by_label("Added: ./scripts/build.sh --release");
    h.get_by_label("Removed: ./scripts/deploy.sh --env \"$INPUT_ENV\"");
    h.get_by_label("Added: ./scripts/deploy.sh --env \"$INPUT_ENV\" --wait");
    h.get_by_label("Unchanged: echo \"Deployed to $INPUT_ENV\"");
    // The parts it leaves are shown as they are.
    h.get_by_label("Description, unchanged");
    let title = "Desktop Swift Heron proposes a change to Deploy preview";
    let described = "Builds the app and puts it on the preview server.";
    assert_eq!(in_sheet(&h, title, described), 1);
    h.get_by_label_contains("Inputs, INPUT_ENV: Simple name, required. Letters from a to z");
    h.get_by_label("Runs for: Desktop Swift Heron and Laptop Quiet Finch");
    h.get_by_label_contains("It also runs for Laptop Quiet Finch.");
    // What accepting saves is the text the sheet shows.
    let s = fake.snapshot();
    let after = shown(&s.proposals[0], 0, &s.projects, &s.me.input_types).unwrap();
    assert_eq!(after.after.line, DEPLOY_AFTER);
    assert_eq!(after.after.label, "Deploy staging");
}

/// So that a change without one isn't taken for something this app left out.
#[test]
fn a_change_from_an_older_version_says_that_it_asks_for_no_reason() {
    let old = |s: &mut UiState| {
        proposals::change_one(s);
        let item = &mut s.proposals[0].items[0];
        item.note = std::mem::take(&mut item.reason);
    };
    let h = ui_harness(with(old));
    label(&h, "Note from Desktop Swift Heron");
    assert!(
        h.query_by_label("Reason from Desktop Swift Heron")
            .is_none()
    );
    let older = "is an older version, which sends a short note in place of a reason.";
    h.get_by_label_contains(older);
    // Something new says what it is for by what it does.
    let h = ui_harness(with(|s| {
        proposals::new_one(s);
        s.proposals[0].items[0].reason.clear();
    }));
    assert!(h.query_by_label_contains(older).is_none());
}

/// A new description is the other computer's words, in a frame that says
/// so; the one it replaces is this computer's.
#[test]
fn a_changed_description_says_whose_words_each_is() {
    let h = ui_harness(with(|s| {
        proposals::change_one(s);
        let What::Change(c) = &mut s.proposals[0].items[0].what else {
            unreachable!()
        };
        c.description = Some("Builds it and puts it on staging.".into());
    }));
    h.get_by_label("Description: changed");
    h.get_by_label("- Before, as it is on this computer");
    let title = "Desktop Swift Heron proposes a change to Deploy preview";
    let before = "Builds the app and puts it on the preview server.";
    assert_eq!(in_sheet(&h, title, before), 1);
    label(&h, "+ After: description from Desktop Swift Heron");
    h.get_by_label("Builds it and puts it on staging.");
}

/// Nothing in what another computer wrote hides: thousands of empty lines
/// or spaces, or of one character, show as how many, a character that
/// shows nothing as its code, and a line too long for the sheet wraps
/// inside it.
#[test]
fn what_hides_in_the_text_shows_as_what_it_is() {
    let h = ui_harness(with(proposals::padded));
    h.get_by_label("Command text, 12,003 lines");
    h.get_by_label(&format!("Line 1: {PADDED}"));
    h.get_by_label("Line 2: 11,999 empty lines");
    h.get_by_label(&format!("Line 12001: {HIDDEN}"));
    h.get_by_label("Line 12002: make");
    h.get_by_label("1,500 spaces");
    h.get_by_label("all");
    h.get_by_label("Line 12003: 2,000 × x");
    h.get_by_label("Builds it.");
    h.get_by_label("U+202E");
    h.get_by_label("Command text, 1 line");
    // In the sheet's one scroll, never wider than the sheet.
    let at = h.get_by_label(&format!("Line 12001: {HIDDEN}")).rect();
    let window = h.ctx.content_rect();
    assert!(
        at.width() <= 640.0 && at.left() >= window.left() && at.right() <= window.right(),
        "{at:?} runs out of the sheet"
    );
    assert!(
        h.query_all_by_role(Role::ScrollView).count() <= 1,
        "the text scrolls in a box of its own"
    );
}

/// A type this computer's user made shows as Settings have it now, rule
/// and all; one gone from there leaves the item unacceptable.
#[test]
fn an_input_type_shows_as_settings_have_it_and_one_gone_says_so() {
    let h = ui_harness(with(|s| proposals::typed_tag(s, Some(r"v\d+\.\d+"))));
    h.get_by_label_contains(
        r"Inputs, INPUT_VERSION: Release tag, required. Text that fits the pattern v\d+\.\d+",
    );
    let mut h = ui_harness(with(|s| proposals::typed_tag(s, None)));
    settle(&mut h);
    h.get_by_label_contains("Inputs, INPUT_VERSION: Release tag, which is gone from Settings");
    let why = "The input type `Release tag` is gone from Settings on this computer, so this \
               can't be accepted as it was proposed. Reject it.";
    h.get_by_label(why);
    let accept = h.get_by_label("Accept");
    assert!(accept.accesskit_node().is_disabled());
}

#[test]
fn ten_items_fit_and_accept_all_comes_after_the_last() {
    let mut h = ui_harness(with(proposals::ten));
    let title = "Desktop Swift Heron proposes 8 new commands, 1 change and Pull files";
    h.get_by_label(title);
    let headings: Vec<_> = h
        .get_all_by_role(Role::Heading)
        .filter(|n| in_dialog(n, title) && n.accesskit_node().data().level() == Some(2))
        .collect();
    assert_eq!(headings.len(), 10);
    h.get_by_label("3. New command: Tag release in garden-planner, Rejected");
    assert!(
        h.get_by_label("1. New command: Lint in garden-planner, Reviewing")
            .accesskit_node()
            .data()
            .is_expanded()
            .unwrap()
    );
    assert!(
        h.query_by_label("Accept Run tests in garden-planner")
            .is_none()
    );
    // What goes for every item is said once.
    let pushes = h
        .get_all_by_label_contains("may push to this computer")
        .count();
    assert_eq!(pushes, 1);
    assert!(
        h.query_by_label("Accept Tag release in garden-planner")
            .is_none(),
        "a decided item has no buttons"
    );
    for (at, name) in [
        (1, "Lint in garden-planner"),
        (8, "Bump version in garden-planner"),
        (9, "the change to Deploy preview in garden-planner"),
        (10, "Pull files for tide-tables"),
    ] {
        if at != 1 {
            open(&mut h, at);
        }
        h.get_by_label(&format!("Accept {name}"));
        h.get_by_label(&format!("Reject {name}"));
    }
    // Accept all comes after every item and the reply; what stays on the
    // window while they scroll accepts nothing.
    let last = h.get_by_label("Pull files for tide-tables").rect();
    let all = h.get_by_label("Accept all").rect();
    assert!(all.top() > last.bottom(), "{all:?} before {last:?}");
    let window = h.ctx.content_rect();
    for stays in ["Decide later", "Reject all"] {
        let at = h.get_by_label(stays).rect();
        assert!(window.contains_rect(at), "{stays} at {at:?} in {window:?}");
    }
}

/// Nothing that accepts stays in sight, so the sheet says where it is.
#[test]
fn the_sheet_says_where_accept_is_until_it_shows() {
    for (set, accept) in [
        (proposals::new_one as fn(&mut UiState), "Accept"),
        (proposals::ten, "Accept all"),
    ] {
        let mut h = build(with(set), Box::new(NoPicker), SIZE, 1.0, false);
        h.run_ok();
        let hint = format!("{accept} is at the end.");
        let (at, later) = (
            h.get_by_label(&hint).rect(),
            h.get_by_label("Decide later").rect(),
        );
        assert!(at.right() < later.left() && later.y_range().contains(at.center().y));
        h.get_by_label(accept).scroll_to_me();
        h.run_ok();
        assert!(h.query_by_label(&hint).is_none(), "{accept} shows");
        let now = h.get_by_label("Decide later").rect();
        assert_eq!(now, later, "nothing moves");
    }
}

fn open(h: &mut H, at: usize) {
    let item = h
        .get_all_by_role(Role::Button)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|s| s.starts_with(&format!("{at}. ")))
        })
        .unwrap();
    assert_eq!(item.accesskit_node().data().is_expanded(), Some(false));
    item.click_accesskit();
    settle(h);
}

#[test]
fn accept_all_waits_for_each_item_then_accepts_every_item_still_waiting() {
    let fake = with(proposals::ten);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    for item in [2, 4, 5, 6, 7, 8, 9, 10] {
        assert!(h.get_by_label("Accept all").accesskit_node().is_disabled());
        open(&mut h, item);
    }
    assert!(!h.get_by_label("Accept all").accesskit_node().is_disabled());
    h.get_by_label("Accept all").click_accesskit();
    h.run_ok();
    let [Action::Proposal(d)] = &fake.actions()[..] else {
        panic!("{:?}", fake.actions())
    };
    assert_eq!(d.id, TEN);
    let at: Vec<usize> = d.items.iter().map(|(at, _)| *at).collect();
    assert_eq!(at, [0, 1, 3, 4, 5, 6, 7, 8, 9]);
    let all_accepted = d
        .items
        .iter()
        .all(|(_, d)| matches!(d, Decision::Accept { .. }));
    assert!(all_accepted, "{:?}", d.items);
}

#[test]
fn a_proposal_waits_behind_an_open_sheet_and_says_so() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Settings").click();
    h.run_ok();
    fake.update(proposals::new_one);
    h.run_ok();
    let titles: Vec<String> = dialogs(&h)
        .iter()
        .map(|d| d.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(titles, ["Settings"]);
    h.get_by_label("Desktop Swift Heron proposed a new command. It shows once you close this.");
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Desktop Swift Heron proposes a new command: Tag release");
}

#[test]
fn deciding_later_puts_it_off_until_asked_for_again() {
    let fake = with(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Decide later").click();
    h.run_ok();
    assert!(dialogs(&h).is_empty());
    h.get_by_label("Inbox. 1 waiting").click();
    h.run_ok();
    h.get_by_label("Review proposed commands").click();
    h.run_ok();
    h.get_by_label("Desktop Swift Heron proposes a new command: Tag release");
    // Escape puts it off the same way.
    h.key_press(egui::Key::Escape);
    h.run_ok();
    assert!(dialogs(&h).is_empty());
    h.get_by_label("Inbox. 1 waiting");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}
