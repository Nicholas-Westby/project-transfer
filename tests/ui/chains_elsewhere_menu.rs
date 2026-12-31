//! The menu that finds a command for a step: this project's are there at
//! once, a field finds one of any project as it is typed, and those of
//! other projects are one step further, by project.

use crate::chain_support::{chain, on, step};
use crate::ui_support::a11y::{focused_name, name, nodes};
use crate::ui_support::chains::{BUILD, TEST};
use crate::ui_support::elsewhere::{
    ANNOUNCE, FORMAT, FORMAT_LINE, LINT, of_tools, with_many, with_release, with_tools,
};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key::{self, ArrowDown, ArrowUp, Backspace, Enter, Escape, Tab};
use egui::accesskit::{Role, Toggled};
use egui::{Event, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::chain::{Chain, CommandRef, Item, When};
use project_transfer::core::{Action, UiState};
use project_transfer::ui::App;
use std::sync::Arc;

type Window = Harness<'static, App>;

const ADD: &str = "+ Add step for the chain";
const FIELD: &str = "Search commands for the chain";
const ON: &str = "From another project";
const BUILT_IN: &str = "Built-in commands";

/// A new chain in garden-planner, on a computer set up by `with`, with the
/// menu for its first step open.
fn open(with: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(with);
    let mut h = ui_harness(fake.clone());
    for button in ["Add command", "Chain"] {
        h.get_by_label(button).click_accesskit();
        h.run_ok();
    }
    h.get_by_role_and_label(Role::TextInput, "Chain name")
        .focus();
    h.run_ok();
    typed(&mut h, "Tidy");
    h.get_by_label(ADD).click();
    h.run_ok();
    assert_eq!(focused_name(&h), FIELD);
    (fake, h)
}

fn typed(h: &mut Window, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_ok();
}

fn press(h: &mut Window, keys: &[Key]) {
    for key in keys {
        h.key_press(*key);
        h.run_ok();
    }
}

fn click(h: &mut Window, name: &str) {
    h.get_by_label(name).click();
    h.run_ok();
}

/// What there is to choose from in the menu, from the top.
fn offered(h: &Window) -> Vec<String> {
    let item = |r| matches!(r, Role::MenuItem | Role::MenuItemRadio);
    let all = nodes(h).into_iter();
    all.filter(|n| item(n.accesskit_node().role()))
        .map(|n| name(&n))
        .collect()
}

/// A click on the row `name` of the menu.
fn take(h: &mut Window, name: &str) {
    h.get_by_role_and_label(Role::MenuItem, name).click();
    h.run_ok();
}

/// The steps that **Add chain** asked to save.
fn added(fake: &FakeBackend, h: &mut Window) -> Chain {
    click(h, "Add chain");
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    edit.steps.clone()
}

fn first(command: impl Into<CommandRef>) -> Item {
    on(When::Always, step(command.into()))
}

#[test]
fn this_projects_commands_are_there_at_once() {
    let (fake, mut h) = open(with_tools);
    let own = ["Install git hooks", "Fetch dependencies", "Test", "Build"];
    let rest = ["Deploy", "Is it up", "Roll back", ON, BUILT_IN];
    assert_eq!(offered(&h), [&own[..], &rest].concat());
    take(&mut h, "Build");
    assert!(offered(&h).is_empty(), "it closes");
    assert_eq!(focused_name(&h), "", "a pointer leaves the keyboard alone");
    assert_eq!(added(&fake, &mut h), chain([first(BUILD)]));
}

#[test]
fn a_project_with_few_commands_and_no_others_has_a_short_menu() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake);
    for button in ["Add command", "Chain", ADD] {
        h.get_by_label(button).click_accesskit();
        h.run_ok();
    }
    let own = ["Install git hooks", "Fetch dependencies"];
    assert_eq!(offered(&h), [&own[..], &[BUILT_IN]].concat());
}

#[test]
fn what_is_typed_finds_here_first_and_enter_takes_it() {
    let (fake, mut h) = open(with_tools);
    typed(&mut h, "te");
    // By name, then by what a description says of it.
    assert_eq!(offered(&h), ["Test", "Announce · shared-tools"]);
    press(&mut h, &[Enter]);
    assert_eq!(focused_name(&h), "+ Add step for the chain");
    // The next one with the keyboard alone, of the other project.
    press(&mut h, &[Enter]);
    typed(&mut h, "form");
    assert_eq!(offered(&h), ["Format · shared-tools"]);
    let under = h.query_by_role_and_label(Role::Label, "shared-tools");
    assert!(under.is_some(), "under its name");
    press(&mut h, &[Enter]);
    assert!(fake.actions().is_empty(), "nothing is saved yet");
    let format = h.get_by_label("Format · shared-tools for step 2");
    assert_eq!(format.accesskit_node().role(), Role::Button);
    let steps = chain([first(TEST), step(of_tools(FORMAT))]);
    assert_eq!(added(&fake, &mut h), steps);
}

#[test]
fn other_projects_are_one_step_on_and_lead_back() {
    let (fake, mut h) = open(with_many);
    take(&mut h, ON);
    let all = offered(&h);
    let back = "From another project, back to this project's commands";
    // The one that a chain here uses, then the others by name.
    assert_eq!(all[..4], [back, "shared-tools", "atlas", "beehive"]);
    assert_eq!(all.len(), 32);
    assert_eq!(focused_name(&h), FIELD, "one can type at once");
    take(&mut h, "shared-tools");
    let of_it = ["Format", "Check links", "Announce"].map(|c| format!("{c} · shared-tools"));
    let back = "shared-tools, back to the projects".to_string();
    assert_eq!(offered(&h), [&[back][..], &of_it].concat());
    let says = format!(
        "Commands of other projects run in their own folder, with this project's in {}.",
        project_transfer::secrets::read_as("CHAIN_FOLDER")
    );
    assert!(h.query_by_label(&says).is_some());
    take(&mut h, "shared-tools, back to the projects");
    assert_eq!(offered(&h).len(), 32);
    take(&mut h, "shared-tools");
    take(&mut h, "Check links · shared-tools");
    assert!(offered(&h).is_empty());
    assert_eq!(added(&fake, &mut h), chain([first(of_tools(LINT))]));
}

/// A screen reader hears the row that they come to as the one with the
/// keyboard, which can type on all the same.
#[test]
fn the_arrows_move_on_and_the_keyboard_stays_in_the_field() {
    let (fake, mut h) = open(with_tools);
    press(&mut h, &[ArrowDown, ArrowDown, ArrowUp]);
    assert_eq!(focused_name(&h), "Fetch dependencies");
    // On past the last command, to the way on and to what is there.
    press(&mut h, &[ArrowDown; 9]);
    assert_eq!(focused_name(&h), BUILT_IN);
    press(&mut h, &[ArrowUp]);
    assert_eq!(focused_name(&h), ON);
    press(&mut h, &[Enter, ArrowDown, ArrowDown]);
    assert_eq!(focused_name(&h), "Announce · shared-tools");
    typed(&mut h, "l");
    assert_eq!(focused_name(&h), FIELD);
    press(&mut h, &[Backspace, ArrowDown, ArrowDown, Enter]);
    assert_eq!(added(&fake, &mut h), chain([first(of_tools(ANNOUNCE))]));
}

/// Escape takes back one thing at a time, and never the sheet under it.
#[test]
fn escape_goes_back_the_way_it_came() {
    let (_, mut h) = open(with_many);
    press(&mut h, &[ArrowDown; 99]);
    press(&mut h, &[ArrowUp, Enter]);
    press(&mut h, &[ArrowDown, ArrowDown, Enter]);
    assert_eq!(offered(&h)[0], "beehive, back to the projects");
    typed(&mut h, "bui");
    assert_eq!(offered(&h)[1..], ["Build · beehive"]);
    press(&mut h, &[Escape]);
    assert_eq!(offered(&h).len(), 4, "all of it again");
    // Back on the project it came from.
    press(&mut h, &[Escape]);
    assert_eq!(offered(&h).len(), 32);
    press(&mut h, &[ArrowDown]);
    assert_eq!(focused_name(&h), "birdsong");
    press(&mut h, &[Escape]);
    assert_eq!(offered(&h)[offered(&h).len() - 2..], [ON, BUILT_IN]);
    press(&mut h, &[Escape]);
    assert!(offered(&h).is_empty());
    assert_eq!(focused_name(&h), ADD, "in the sheet still");
    // It starts anew the next time.
    press(&mut h, &[Enter]);
    assert_eq!(offered(&h)[0], "Install git hooks");
}

#[test]
fn it_says_what_it_does_not_find_and_what_more_there_is() {
    let (_, mut h) = open(with_many);
    typed(&mut h, "bake");
    assert!(offered(&h).is_empty());
    assert!(h.query_by_label("Nothing matches “bake”.").is_some());
    press(&mut h, &[Enter]);
    assert_eq!(focused_name(&h), FIELD, "Enter takes nothing then");
    press(&mut h, &[Backspace; 4]);
    typed(&mut h, "t");
    let more = h.query_by_label_contains("more. Keep typing to narrow them down.");
    assert!(more.is_some());
}

/// To look at the menu of a step and leave it by Enter changes nothing.
#[test]
fn it_opens_on_the_command_a_step_has() {
    for (opener, now) in [
        ("Test for step 2", "Test"),
        (
            "Announce · shared-tools for step 3.3",
            "Announce · shared-tools",
        ),
    ] {
        let fake = FakeBackend::seeded();
        fake.update(|s| with_release(s, &[]));
        let mut h = ui_harness(fake.clone());
        click(&mut h, "Edit Release");
        h.get_by_label(opener).focus();
        h.run_ok();
        press(&mut h, &[Enter]);
        let chosen: Vec<_> = nodes(&h)
            .into_iter()
            .filter(|n| n.accesskit_node().role() == Role::MenuItemRadio)
            .filter(|n| n.accesskit_node().toggled() == Some(Toggled::True))
            .map(|n| name(&n))
            .collect();
        assert_eq!(chosen, [now]);
        press(&mut h, &[Enter]);
        assert_eq!(focused_name(&h), opener);
        // Another one takes its place.
        press(&mut h, &[Enter]);
        typed(&mut h, "links");
        press(&mut h, &[Enter]);
        assert!(focused_name(&h).starts_with("Check links · shared-tools"));
    }
}

/// A row says what it runs beside the menu, also while the keyboard is in
/// the field.
#[test]
fn a_command_shows_its_script_as_the_arrows_come_to_it() {
    let (_, mut h) = open(with_tools);
    typed(&mut h, "format");
    let shows = |h: &Window| h.query_all_by_label(FORMAT_LINE).next().is_some();
    assert!(!shows(&h));
    press(&mut h, &[ArrowDown]);
    h.run_steps(5);
    assert!(shows(&h));
}

/// Tab goes on into the rows, and out of the menu, which then closes.
#[test]
fn tab_reaches_every_row_and_leaves_the_menu_behind_it() {
    let (_, mut h) = open(with_tools);
    typed(&mut h, "form");
    press(&mut h, &[Tab]);
    assert_eq!(focused_name(&h), "Format · shared-tools");
    press(&mut h, &[Tab]);
    assert!(offered(&h).is_empty());
}

/// The pointer lights the row it moves to, and one at rest nothing.
#[test]
fn enter_takes_the_row_the_pointer_moved_to() {
    let (fake, mut h) = open(with_tools);
    let deploy = h.get_by_label("Deploy").rect().center();
    h.hover_at(deploy);
    h.run_ok();
    h.hover_at(deploy + vec2(3.0, 0.0));
    h.run_ok();
    press(&mut h, &[ArrowDown, Enter]);
    let check = crate::ui_support::chains::CHECK;
    assert_eq!(added(&fake, &mut h), chain([first(check)]));
}
