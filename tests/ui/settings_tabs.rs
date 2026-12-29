//! Settings' tabs: where each one starts, what it keeps while Settings
//! stays open, and how one says that a field on another holds up saving.

use super::chains::{click, enter};
use crate::ui_support::{FakeBackend, NoPicker, build};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

type Window = Harness<'static, App>;

const NAME: &str = "Name of this computer";
const TIMEOUT: &str = "Timeout in minutes";
/// Far down General and Advanced: the keyboard there scrolls each.
const PROPOSE: &str = "Let paired computers propose commands";
const TRANSFERS: &str = "Let programs push and pull projects";

/// A window short enough for General and Advanced to scroll.
fn settings() -> Window {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [900.0, 600.0],
        1.0,
        false,
    );
    h.run_ok();
    click(&mut h, "Settings");
    h
}

fn top_of(h: &Window, field: &str) -> f32 {
    h.get_by_role_and_label(Role::TextInput, field).rect().top()
}

/// Gives the checkbox `label` the keyboard, which scrolls it into sight.
fn reach(h: &mut Window, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label).focus();
    h.run_ok();
    h.run_ok();
}

fn off(h: &Window, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    b.accesskit_node().is_disabled()
}

#[test]
fn settings_open_at_the_top_of_each_tab_however_they_were_left() {
    let mut h = settings();
    let name = top_of(&h, NAME);
    click(&mut h, "Advanced");
    let timeout = top_of(&h, TIMEOUT);
    reach(&mut h, TRANSFERS);
    assert!(top_of(&h, TIMEOUT) < timeout, "Advanced scrolled");
    click(&mut h, "General");
    reach(&mut h, PROPOSE);
    assert!(top_of(&h, NAME) < name, "General scrolled");
    click(&mut h, "Cancel");

    click(&mut h, "Settings");
    assert_eq!(top_of(&h, NAME), name);
    click(&mut h, "Advanced");
    assert_eq!(top_of(&h, TIMEOUT), timeout);
}

#[test]
fn a_tab_keeps_its_place_while_settings_stay_open() {
    let mut h = settings();
    click(&mut h, "Advanced");
    let top = top_of(&h, TIMEOUT);
    reach(&mut h, TRANSFERS);
    let scrolled = top_of(&h, TIMEOUT);
    assert!(scrolled < top);
    for tab in ["Ignore list", "General", "Advanced"] {
        click(&mut h, tab);
    }
    assert_eq!(top_of(&h, TIMEOUT), scrolled);
}

#[test]
fn a_field_that_holds_up_saving_is_named_from_the_other_tabs() {
    const ELSEWHERE: &str = "Check the highlighted fields in Advanced.";
    let mut h = settings();
    click(&mut h, "Advanced");
    let field = h.get_by_role_and_label(Role::TextInput, TIMEOUT);
    field.focus();
    field.type_text("1");
    h.run_ok();
    // 101 minutes: the field says so itself, and its own tab needs no more.
    h.get_by_label("Enter a whole number from 1 to 60 minutes.");
    assert!(h.query_by_label(ELSEWHERE).is_none());
    assert!(off(&h, "Save settings"));
    for tab in ["General", "Ignore list"] {
        click(&mut h, tab);
        h.get_by_label(ELSEWHERE);
        assert!(off(&h, "Save settings"), "on {tab}");
    }
}

/// Saving closes the sheet, and a refusal that came after it would leave
/// no field to put the name right in.
#[test]
fn a_name_that_reads_as_the_apps_own_words_holds_up_saving_and_its_field_says_why() {
    const ELSEWHERE: &str = "Check this computer's name in General.";
    let refused = |h: &Window| {
        let mut said = h.query_all_by_label_contains("reads as the app's own words");
        said.next().is_some()
    };
    let mut h = settings();
    assert!(!refused(&h) && !off(&h, "Save settings"));
    for taken in ["This computer.", "Unnamed computer 0a1b2c3d"] {
        enter(&mut h, NAME, taken);
        assert!(refused(&h), "{taken}");
        assert!(off(&h, "Save settings"), "{taken}");
        assert!(h.query_by_label(ELSEWHERE).is_none());
    }
    click(&mut h, "Advanced");
    h.get_by_label(ELSEWHERE);
    assert!(off(&h, "Save settings"));
    click(&mut h, "General");
    enter(&mut h, NAME, "Studio Calm Otter");
    assert!(!refused(&h) && !off(&h, "Save settings"));
    // A field left empty says what it needs too.
    enter(&mut h, NAME, " ");
    h.get_by_label("Enter a name for this computer.");
    assert!(off(&h, "Save settings"));
}
