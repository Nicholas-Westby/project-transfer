//! Steps of a chain that the app does itself: the page of the menu that has
//! them, what the editor says of one and asks for it, and how the sheets
//! that show a chain tell them.

use super::chains::click;
use super::compact::{H, window};
use crate::chain_support::{chain, on, step};
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{focused_name, name, nodes};
use crate::ui_support::chain_tasks::{desktop, offered, proposed, under_way, with_hand_over};
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui::Event;
use egui::Key::{ArrowDown, Enter, Escape};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::chain::{BuiltIn, Chain, Task, When};
use project_transfer::core::{Action, UiState};
use project_transfer::model::Permissions;
use std::sync::Arc;

const ADD: &str = "+ Add step for the chain";
const PAGE: &str = "Built-in commands";
const BACK: &str = "Built-in commands, back to this project's commands";
const HERON: &str = "Desktop Swift Heron";
const FINCH: &str = "Laptop Quiet Finch";

fn offered_steps(h: &H) -> Vec<String> {
    let item = |r| matches!(r, Role::MenuItem | Role::MenuItemRadio);
    let all = nodes(h).into_iter();
    all.filter(|n| item(n.accesskit_node().role()))
        .map(|n| name(&n))
        .collect()
}

fn says(h: &H, text: &str) -> bool {
    nodes(h).iter().any(|n| {
        let said = n.accesskit_node().value().unwrap_or_default();
        said.contains(text) || name(n).contains(text)
    })
}

/// A new chain `Tidy`, with the menu for its first step open.
fn new_chain(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let (f, mut h) = window(set);
    for button in ["Add command", "Chain"] {
        click(&mut h, button);
    }
    h.get_by_role_and_label(Role::TextInput, "Chain name")
        .focus();
    h.run_ok();
    h.event(Event::Text("Tidy".into()));
    h.run_ok();
    click(&mut h, ADD);
    (f, h)
}

fn saved(f: &FakeBackend) -> Chain {
    let actions = f.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    edit.steps.clone()
}

#[test]
fn the_page_has_those_of_this_computer_and_then_each_paired_ones() {
    let (f, mut h) = new_chain(|_| ());
    click(&mut h, PAGE);
    let all = offered_steps(&h);
    assert_eq!(all[..3], [BACK, "Environment", "Backup"]);
    let with = |x: &str| {
        [
            format!("Push files to {x}"),
            format!("Pull files from {x}"),
            format!("Compare project with {x}"),
            format!("Transfer status with {x}"),
        ]
    };
    assert_eq!(all[3..11], [with(HERON), with(FINCH)].concat());
    click(&mut h, "Pull files from Laptop Quiet Finch");
    assert!(offered_steps(&h).is_empty(), "it closes");
    click(&mut h, "Add chain");
    let pull = BuiltIn::with(Task::PullFiles, LAPTOP, FINCH);
    assert_eq!(saved(&f), chain([on(When::Always, step(pull))]));
}

#[test]
fn a_project_without_commands_can_have_a_chain_of_them() {
    let (f, mut h) = new_chain(|s| s.projects[0].commands.clear());
    // There is nothing else to choose from, so they are there at once.
    assert_eq!(offered_steps(&h)[..2], ["Environment", "Backup"]);
    click(&mut h, "Backup");
    click(&mut h, "Add chain");
    let backup = BuiltIn::alone(Task::Backup);
    assert_eq!(saved(&f), chain([on(When::Always, step(backup))]));
}

#[test]
fn typing_finds_them_by_what_people_call_them() {
    let (_, mut h) = new_chain(|_| ());
    h.event(Event::Text("sync".into()));
    h.run_ok();
    let all = offered_steps(&h);
    assert!(all.contains(&format!("Push files to {HERON}")), "{all:?}");
    assert!(!all.contains(&"Environment".into()), "{all:?}");
    h.key_press(Escape);
    h.run_ok();
    h.event(Event::Text("restore".into()));
    h.run_ok();
    assert!(offered_steps(&h).is_empty());
    assert!(says(&h, "Restore can't be a step, as it closes the app."));
}

/// Nobody looks a step over, so going over what someone changed there is
/// this user's choice, made where they can read what it means.
#[test]
fn a_push_says_what_happens_to_changes_on_the_other_computer() {
    let (f, mut h) = new_chain(|_| ());
    click(&mut h, PAGE);
    click(&mut h, "Push files to Desktop Swift Heron");
    let stops = format!("If {HERON} has changes of its own, the step copies nothing and fails.");
    assert!(says(&h, &stops));
    let tick = format!("Replace changes made on {HERON} for step 1");
    let ticked = |h: &H| h.get_by_label(&tick).accesskit_node().toggled();
    assert_eq!(ticked(&h), Some(Toggled::False));
    click(&mut h, &tick);
    assert_eq!(ticked(&h), Some(Toggled::True));
    assert!(!says(&h, &stops));
    let goes = format!(
        "Files changed, added or removed on {HERON} become like the ones here without asking."
    );
    assert!(says(&h, &goes));
    click(&mut h, "Add chain");
    let push = BuiltIn {
        over: true,
        ..desktop(Task::PushFiles)
    };
    assert_eq!(saved(&f), chain([on(When::Always, step(push))]));
}

#[test]
fn a_step_that_would_fail_now_says_so_in_the_editor() {
    let (_, mut h) = window(|s| {
        with_hand_over(s, &[]);
        let nothing = Permissions {
            may_push_to_me: false,
            may_pull_from_me: false,
        };
        s.peers.retain(|v| v.peer.id != DESKTOP);
        for v in s.peers.iter_mut().filter(|v| v.peer.id == LAPTOP) {
            v.peer.granted = nothing;
        }
    });
    click(&mut h, "Edit Hand over");
    assert!(says(
        &h,
        &format!("{HERON} is no longer paired with this computer."),
    ));
    assert!(says(
        &h,
        &format!("{FINCH} doesn't let this computer push to it now, so this step would fail."),
    ));
}

/// Where a command's script would stand is what the step does.
#[test]
fn the_sheets_that_show_a_chain_say_what_such_a_step_does() {
    let push = desktop(Task::PushFiles);
    let over = BuiltIn { over: true, ..push };
    let (_, mut h) = window(|s| with_hand_over(s, &[]));
    click(&mut h, "Run Hand over");
    assert!(says(&h, &over.title()));
    assert!(says(&h, &over.about()), "{}", over.about());
    let (_, mut h) = window(offered);
    // Further down than the window shows.
    h.get_by_label("Run Hand over").click_accesskit();
    h.run_ok();
    assert!(says(&h, &over.title()));
}

#[test]
fn a_run_says_what_it_waits_for_and_a_proposal_what_it_would_do() {
    let (_, h) = window(under_way);
    assert!(says(&h, "Waiting for approval on Desktop Swift Heron"));
    let (_, h) = window(proposed);
    assert!(says(&h, "Push files to Desktop Swift Heron"));
}

/// Enter goes on to the page, and Escape back from it, as with the projects.
#[test]
fn escape_leads_back_to_where_the_page_was_opened() {
    let (_, mut h) = new_chain(|_| ());
    for key in [ArrowDown, ArrowDown, ArrowDown, Enter] {
        h.key_press(key);
        h.run_ok();
    }
    assert_eq!(offered_steps(&h)[0], BACK);
    h.key_press(Escape);
    h.run_ok();
    assert_eq!(offered_steps(&h).last().unwrap(), PAGE);
    h.key_press(ArrowDown);
    h.run_ok();
    assert_eq!(focused_name(&h), PAGE, "on from there");
    h.key_press(Escape);
    h.run_ok();
    assert!(offered_steps(&h).is_empty());
    assert_eq!(focused_name(&h), ADD);
}
