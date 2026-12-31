//! The chain editor with the keyboard alone: whatever a key adds, moves or
//! removes, the keyboard is on something useful next, never on nothing.

use crate::ui_support::a11y::{focus_in_dialog, focused_name, in_dialog, name, nodes, takes_focus};
use crate::ui_support::chains::with_release;
use crate::ui_support::remote::LAPTOP;
use crate::ui_support::{FakeBackend, NoPicker, build};
use egui::Key::{self, ArrowDown, Enter};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use project_transfer::ui::App;

type Window = Harness<'static, App>;

const SHEET: &str = "Edit chain";

/// The editor, tall enough for all of the chain `Release`: steps 1, 2.1,
/// 2.2, 2.3.1 and 3, which the laptop may run.
fn editor() -> Window {
    let fake = FakeBackend::seeded();
    fake.update(|s| with_release(s, &[LAPTOP]));
    let mut h = build(fake, Box::new(NoPicker), [1100.0, 2400.0], 1.0, false);
    h.run_ok();
    press(&mut h, "Edit Release", &[Enter]);
    h
}

/// Puts the keyboard on the control `label`, in the sheet if one is open,
/// and presses `keys`.
fn press(h: &mut Window, label: &str, keys: &[Key]) {
    let named = |n: &egui_kittest::Node<'_>| takes_focus(n) && name(n) == label;
    let found = nodes(h).into_iter().rfind(named);
    found.unwrap_or_else(|| panic!("no `{label}`")).focus();
    h.run_ok();
    assert_eq!(focused_name(h), label);
    then(h, keys);
}

fn then(h: &mut Window, keys: &[Key]) {
    for key in keys {
        h.key_press(*key);
        h.run_ok();
    }
}

#[test]
fn a_new_group_gets_the_keyboard_for_its_name() {
    for (place, new) in [("the chain", "4"), ("group 2", "2.4")] {
        let mut h = editor();
        press(&mut h, &format!("+ Add group for {place}"), &[Enter]);
        assert_eq!(focused_name(&h), format!("Name of group {new}"));
        // Its steps are a few stops on.
        press(
            &mut h,
            &format!("+ Add step for group {new}"),
            &[Enter, Enter],
        );
        assert_eq!(focused_name(&h), format!("+ Add step for group {new}"));
    }
}

#[test]
fn one_step_after_another_is_added_from_the_same_button() {
    let mut h = editor();
    press(&mut h, "+ Add step for the chain", &[]);
    for step in ["step 4", "step 5", "step 6"] {
        then(&mut h, &[Enter, ArrowDown, Enter]);
        assert_eq!(focused_name(&h), "+ Add step for the chain", "{step}");
        let remove = format!("Remove {step}");
        assert!(nodes(&h).iter().any(|n| name(n) == remove), "{remove}");
    }
}

#[test]
fn after_a_removal_the_keyboard_is_on_what_is_next_to_it() {
    let mut h = editor();
    // The group that came after it, then the one step left beside that.
    press(&mut h, "Remove step 1", &[Enter]);
    assert_eq!(focused_name(&h), "Remove group 1");
    press(&mut h, "Remove step 2", &[Enter]);
    assert_eq!(focused_name(&h), "Remove group 1");
    // The last ones of a group, down to where a new one can be added.
    press(&mut h, "Remove step 1.3.1", &[Enter]);
    assert_eq!(focused_name(&h), "+ Add step for group 1.3");
    press(&mut h, "Remove group 1.3", &[Enter]);
    assert_eq!(focused_name(&h), "Remove step 1.2");
    then(&mut h, &[Enter, Enter]);
    assert_eq!(focused_name(&h), "+ Add step for group 1");
    press(&mut h, "Remove group 1", &[Enter]);
    assert_eq!(focused_name(&h), "+ Add step for the chain");
}

/// So that pressing Enter twice, to look at a menu and leave it, changes
/// nothing. The one of a step's command is in `chains_elsewhere_menu`.
#[test]
fn a_menu_opens_on_what_is_chosen() {
    for (chosen, tag) in [
        ("If any earlier step or group failed", "step 3"),
        ("Until it passes", "step 1"),
    ] {
        let mut h = editor();
        let opener = format!("{chosen} for {tag}");
        press(&mut h, &opener, &[Enter]);
        assert_eq!(focused_name(&h), chosen);
        assert!(in_menu(&h), "{chosen}");
        then(&mut h, &[Enter]);
        assert_eq!(focused_name(&h), opener);
    }
}

/// Every control of the sheet, so that one added later is held to it too.
#[test]
fn no_control_leaves_the_keyboard_on_nothing() {
    let stays = |n: &egui_kittest::Node<'_>| {
        let n = n.accesskit_node();
        // egui's own fields let go of the keyboard on Enter, in any sheet.
        let field = matches!(n.role(), Role::TextInput | Role::MultilineTextInput);
        !field && !n.is_disabled()
    };
    let closes = ["Save chain", "Cancel"];
    let all: Vec<String> = nodes(&editor())
        .iter()
        .filter(|n| takes_focus(n) && in_dialog(n, SHEET) && stays(n))
        .map(name)
        .filter(|name| !closes.contains(&name.as_str()))
        .collect();
    assert!(all.len() > 40, "{all:?}");
    for label in &all {
        let mut h = editor();
        press(&mut h, label, &[Enter]);
        if in_menu(&h) {
            then(&mut h, &[ArrowDown, ArrowDown, Enter]);
        }
        let on = focused_name(&h);
        assert!(focus_in_dialog(&h, SHEET), "{label}: `{on}`");
    }
}

fn in_menu(h: &Window) -> bool {
    let item = |r| matches!(r, Role::MenuItem | Role::MenuItemRadio);
    nodes(h)
        .iter()
        .any(|n| n.is_focused() && item(n.accesskit_node().role()))
}
