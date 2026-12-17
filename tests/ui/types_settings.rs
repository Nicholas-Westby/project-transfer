//! The types of input in Settings: making one, what its editor says while
//! it is being made, changing and removing one.

use crate::ui_support::typed::{ticket, type_into};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::input_types::CustomType;
use project_transfer::ui::{App, Sheet};
use std::sync::Arc;

fn with_ticket() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.input_types = vec![ticket()]);
    fake
}

fn open_settings(fake: &Arc<FakeBackend>) -> Harness<'static, App> {
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Settings").click();
    h.run();
    h.get_by_label("Advanced").click();
    h.run();
    h
}

/// Settings is long and this part is far down it, so nothing here goes by
/// where things are on the window.
fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    h.run();
}

/// The types the window asked to have saved.
fn saved(fake: &FakeBackend) -> Vec<CustomType> {
    match &fake.actions()[..] {
        [Action::SetInputTypes(types)] => types.clone(),
        other => panic!("expected the types to be saved, got {other:?}"),
    }
}

#[test]
fn a_type_is_made_in_settings_and_saved_with_them() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(&fake);
    click(&mut h, "Add a type");
    h.get_by_label("New input type");
    type_into(&mut h, "Name of the type", "Ticket number");
    type_into(&mut h, "Pattern", r"[A-Z]{2}-\d{4}");
    type_into(&mut h, "Values that fit", "AB-1234");
    type_into(&mut h, "Values that don't fit", "ab-1234");
    click(&mut h, "Add type");
    // It joins the list with what it takes, and nothing is saved yet.
    h.get_by_label("Ticket number");
    h.get_by_label_contains("Fits: AB-1234. Doesn't fit: ab-1234.");
    assert!(fake.actions().is_empty());
    click(&mut h, "Save settings");
    let types = saved(&fake);
    let want = CustomType {
        id: types[0].id,
        ..ticket()
    };
    assert_eq!(types, [want]);
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn the_editor_says_what_is_wrong_where_it_is_fixed() {
    let fake = with_ticket();
    let mut h = open_settings(&fake);
    click(&mut h, "Add a type");
    // Nothing is held against a part that is only not filled in yet.
    assert!(h.query_by_label("Give the type a name.").is_none());
    // What can be seen to be wrong is said as it is typed.
    type_into(&mut h, "Name of the type", "ticket NUMBER");
    h.get_by_label("Another type is called “Ticket number”. Choose a different name.");
    type_into(&mut h, "Pattern", "[A-Z");
    h.get_by_label_contains("The pattern can't be read");
    h.get_by_label("Values can be tried once the pattern can be read.");
    type_into(&mut h, "Pattern", "]+");
    type_into(&mut h, "Values that fit", "ab");
    h.get_by_label("“ab” is listed as fitting, but the pattern refuses it.");
    // Its button says what is still missing instead of adding it.
    click(&mut h, "Add type");
    h.get_by_label("New input type");
    assert!(fake.actions().is_empty());
}

#[test]
fn adding_a_blank_type_says_what_to_fill_in() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(&fake);
    click(&mut h, "Add a type");
    // Something typed, so the editor is not just closed.
    type_into(&mut h, "Values that don't fit", "x");
    click(&mut h, "Add type");
    h.get_by_label("Give the type a name.");
    h.get_by_label("Write a pattern for values to fit.");
    h.get_by_label("Add a value that fits, so whoever fills this in sees what to type.");
}

#[test]
fn each_tick_says_what_it_means_and_a_value_can_be_tried() {
    let fake = with_ticket();
    let mut h = open_settings(&fake);
    click(&mut h, "Edit the type Ticket number");
    h.get_by_label("Edit input type");
    h.get_by_label("An empty value doesn't fit.");
    h.get_by_label_contains("takes a, not A.");
    h.get_by_label("A value with more than one line doesn't fit.");
    h.get_by_label("An empty value doesn't fit, whatever the pattern.");
    type_into(&mut h, "Try a value", "ab-1234");
    h.get_by_label("This value doesn't fit.");
    h.get_by_role_and_label(Role::CheckBox, "Ignore upper and lower case")
        .click_accesskit();
    h.run();
    h.get_by_label("This value fits.");
    h.get_by_label_contains("takes a and A.");
    // The value listed as not fitting now fits, which has to be put right.
    h.get_by_label("“ab-1234” is listed as not fitting, but the pattern takes it.");
    h.get_by_role_and_label(Role::CheckBox, "Allow an empty value")
        .click_accesskit();
    h.run();
    h.get_by_label("An empty value fits, whatever the pattern.");
}

#[test]
fn a_changed_type_replaces_the_one_it_was() {
    let fake = with_ticket();
    let mut h = open_settings(&fake);
    click(&mut h, "Edit the type Ticket number");
    h.get_by_role_and_label(Role::CheckBox, "Allow an empty value")
        .click_accesskit();
    h.run();
    click(&mut h, "Save type");
    click(&mut h, "Save settings");
    let want = CustomType {
        allow_empty: true,
        ..ticket()
    };
    assert_eq!(saved(&fake), [want]);
}

#[test]
fn a_type_is_removed_with_the_settings() {
    let fake = with_ticket();
    let mut h = open_settings(&fake);
    click(&mut h, "Remove the type Ticket number");
    assert!(fake.actions().is_empty());
    click(&mut h, "Save settings");
    assert_eq!(saved(&fake), []);
}

#[test]
fn the_editor_opens_over_settings_and_returns_to_them() {
    let fake = with_ticket();
    let mut h = open_settings(&fake);
    click(&mut h, "Add a type");
    // Its own buttons are the only ones: nothing else can be saved by
    // mistake while a type is half made.
    assert!(
        h.query_by_role_and_label(Role::Button, "Save settings")
            .is_none()
    );
    let name = h.get_by_role_and_label(Role::TextInput, "Name of the type");
    assert!(name.is_focused(), "typing can start at once");
    click(&mut h, "Cancel");
    h.get_by_role_and_label(Role::Button, "Save settings");
    h.get_by_label("Ticket number");
    click(&mut h, "Save settings");
    assert!(fake.actions().is_empty(), "nothing changed");
}

#[test]
fn escape_closes_an_editor_only_while_nothing_was_typed_in_it() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(&fake);
    click(&mut h, "Add a type");
    type_into(&mut h, "Name of the type", "Day of the week");
    h.key_press(egui::Key::Escape);
    h.run();
    h.get_by_label("New input type");
    click(&mut h, "Cancel");
    // An untouched one closes, back to Settings rather than past them.
    click(&mut h, "Add a type");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label("New input type").is_none());
    assert!(matches!(h.state().view.sheet, Sheet::Settings(_)));
    h.get_by_role_and_label(Role::Button, "Save settings");
}

#[test]
fn types_made_or_changed_are_not_lost_to_escape_and_say_they_are_not_saved() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(&fake);
    let unsaved = "Not saved yet. Save settings to keep the changes to these types.";
    assert!(h.query_by_label(unsaved).is_none());
    click(&mut h, "Add a type");
    type_into(&mut h, "Name of the type", "Ticket number");
    type_into(&mut h, "Pattern", r"[A-Z]{2}-\d{4}");
    type_into(&mut h, "Values that fit", "AB-1234");
    click(&mut h, "Add type");
    // The editor's button only brought the type as far as this list.
    h.get_by_label(unsaved);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(matches!(h.state().view.sheet, Sheet::Settings(_)));
    h.get_by_label("Ticket number");
    // Cancel is how to drop them, and says so by its name.
    click(&mut h, "Cancel");
    assert_eq!(h.state().view.sheet, Sheet::None);
    assert!(fake.actions().is_empty());

    // Settings as they were saved still close with Escape.
    let mut h = open_settings(&fake);
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn settings_list_what_the_apps_own_types_take() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(&fake);
    h.get_by_label("The app's own types").click_accesskit();
    h.run();
    h.get_by_label("Whole number");
    h.get_by_label("Path in the project folder");
    h.get_by_label_contains("Doesn't fit: ../secrets.txt");
}
