//! A sheet for the keyboard and screen readers: it is a dialog named by
//! its title, the keyboard goes into it and back to what opened it, and
//! what lies under it answers nothing.

use super::compact_reveal::click_at;
use crate::ui_support::a11y::{dialogs, focus_in_dialog, focused_name};
use crate::ui_support::{FakeBackend, SIZE, build, sample_preview, with_pair_prompt};
use egui::accesskit::Role;
use egui::{Event, Key, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::TransferState;
use project_transfer::ui::App;

type H = Harness<'static, App>;

/// Picks a folder at once, where the window would ask for one.
struct Picker;

impl project_transfer::ui::FolderPicker for Picker {
    fn pick_folder(&self, _title: &str) -> Option<std::path::PathBuf> {
        Some("/Users/jdoe/Dev/seed-catalog".into())
    }

    fn pick_files(&self, _title: &str, _many: bool) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
}

fn app(fake: std::sync::Arc<FakeBackend>) -> H {
    let mut h = build(fake, Box::new(Picker), SIZE, 1.0, false);
    h.run_ok();
    h
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// Opens what `label` opens the way the keyboard does.
fn open(h: &mut H, label: &str) {
    // A button: the tooltip it shows with the keyboard on it bears its name.
    let opener = h.query_by_role_and_label(Role::Button, label);
    let opener = opener.or_else(|| h.query_by_role_and_label(Role::ComboBox, label));
    opener.unwrap_or_else(|| h.get_by_label(label)).focus();
    h.run_ok();
    press(h, Key::Enter);
}

/// What opens each sheet, and the sheet's title.
const SHEETS: [(&str, &str); 6] = [
    ("Settings", "Settings"),
    ("Help", "Help"),
    ("New project", "New project"),
    ("Delete project", "Delete garden-planner?"),
    ("Add command", "Add command"),
    ("Run Fetch dependencies", "Run Fetch dependencies?"),
];

#[test]
fn a_sheet_is_one_dialog_named_by_its_title() {
    for (opener, title) in SHEETS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        let found = dialogs(&h);
        let names: Vec<_> = found.iter().map(|d| d.accesskit_node().label()).collect();
        assert_eq!(names, [Some(title.to_string())], "{opener}");
        assert!(found[0].accesskit_node().is_modal(), "{opener}");
    }
}

#[test]
fn the_keyboard_goes_into_a_sheet_that_opens() {
    for (opener, title) in SHEETS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        assert!(focus_in_dialog(&h, title), "{opener}: {}", focused_name(&h));
    }
}

#[test]
fn escape_and_cancel_give_the_keyboard_back_to_what_opened_the_sheet() {
    for (opener, title) in SHEETS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        press(&mut h, Key::Escape);
        assert!(dialogs(&h).is_empty(), "{opener}: Escape closes it");
        assert_eq!(focused_name(&h), opener, "after Escape");

        let close = if title == "Help" { "Close" } else { "Cancel" };
        open(&mut h, opener);
        h.get_by_label(close).focus();
        h.run_ok();
        press(&mut h, Key::Enter);
        assert!(dialogs(&h).is_empty(), "{opener}: {close} closes it");
        assert_eq!(focused_name(&h), opener, "after {close}");
        // Opened again, a sheet draws its controls in its first frame,
        // where the Enter that opened it is still pressed.
        open(&mut h, opener);
        assert_eq!(dialogs(&h).len(), 1, "{opener}: open the third time");
    }
}

/// A script isn't soon written again: only Cancel lets go of one.
#[test]
fn a_click_beside_a_command_sheet_keeps_what_was_typed() {
    let beside = Pos2::new(SIZE[0] - 20.0, SIZE[1] / 2.0);
    for opener in ["Add command", "Edit Fetch dependencies"] {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        click_at(&mut h, beside);
        h.run_ok();
        assert!(dialogs(&h).is_empty(), "{opener}: nothing typed yet");
        for field in ["Label", "Command"] {
            open(&mut h, opener);
            let field = h.get_by_role_and_label(Role::TextInput, field);
            field.focus();
            h.run_ok();
            h.event(Event::Text("deno task start".into()));
            h.run_ok();
            click_at(&mut h, beside);
            press(&mut h, Key::Escape);
            assert_eq!(dialogs(&h).len(), 1, "{opener}: it stays");
            h.get_by_label("Cancel").click();
            h.run_ok();
            assert!(dialogs(&h).is_empty(), "{opener}: Cancel closes it");
        }
    }
}

#[test]
fn a_sheet_over_a_sheet_gives_the_keyboard_back_to_the_one_under_it() {
    let mut h = app(FakeBackend::seeded());
    open(&mut h, "Desktop Swift Heron, choose a computer");
    open(&mut h, "Manage paired computers…");
    let unpair = crate::ui_support::buttons(&h, "Unpair").next().unwrap();
    unpair.focus();
    h.run_ok();
    press(&mut h, Key::Enter);
    let title = "Unpair Desktop Swift Heron?";
    assert!(focus_in_dialog(&h, title), "{}", focused_name(&h));
    press(&mut h, Key::Escape);
    assert_eq!(focused_name(&h), "Unpair Desktop Swift Heron");
    assert_eq!(dialogs(&h).len(), 1);
}

#[test]
fn what_is_under_a_sheet_refuses_a_screen_readers_click() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    open(&mut h, "Settings");
    for under in ["Delete project", "Star", "Add command"] {
        h.get_by_label(under).click_accesskit();
        h.run_ok();
    }
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    assert!(h.query_by_label("Delete garden-planner?").is_none());
    assert_eq!(dialogs(&h).len(), 1);
}

#[test]
fn what_is_under_a_sheet_takes_no_focus_from_a_screen_reader() {
    let mut h = app(FakeBackend::seeded());
    open(&mut h, "Settings");
    h.get_by_label("Delete project").focus();
    h.run_ok();
    assert!(focus_in_dialog(&h, "Settings"), "{}", focused_name(&h));
    // Enter presses what has the keyboard, which must not be under the sheet.
    press(&mut h, Key::Enter);
    assert!(h.query_by_label("Delete garden-planner?").is_none());
}

#[test]
fn an_arrow_key_leaves_the_keyboard_in_the_sheet() {
    let mut h = app(FakeBackend::seeded());
    open(&mut h, "Settings");
    for key in [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::ArrowLeft,
        Key::ArrowRight,
    ] {
        h.get_by_label("Cancel").focus();
        h.run_ok();
        press(&mut h, key);
        assert!(
            focus_in_dialog(&h, "Settings"),
            "{key:?}: {}",
            focused_name(&h)
        );
    }
}

#[test]
fn a_sheet_that_comes_by_itself_takes_the_keyboard_and_gives_it_back() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    h.get_by_label("Description").focus();
    h.run_ok();
    fake.update(with_pair_prompt);
    h.run_ok();
    let title = "Mini Brisk Lynx wants to pair";
    assert!(focus_in_dialog(&h, title), "{}", focused_name(&h));
    // On its title, so that a key meant for the description presses nothing.
    assert_eq!(focused_name(&h), title);
    press(&mut h, Key::Enter);
    press(&mut h, Key::Space);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    press(&mut h, Key::Tab);
    let first = "Let Mini Brisk Lynx push to this computer (overwrite this computer's files)";
    assert_eq!(focused_name(&h), first);
    fake.update(|s| s.pair_prompt = None);
    h.run_ok();
    assert!(h.get_by_label("Description").is_focused());
}

#[test]
fn a_transfers_steps_hand_on_what_opened_the_first() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    let push = "Push to Desktop Swift Heron";
    h.get_by_label(push).focus();
    h.run_ok();
    fake.update(|s| s.transfer = TransferState::Preparing);
    h.run_ok();
    assert!(
        focus_in_dialog(&h, "Comparing folders"),
        "{}",
        focused_name(&h)
    );
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    h.run_ok();
    let title = "Push garden-planner to Desktop Swift Heron";
    assert!(focus_in_dialog(&h, title), "{}", focused_name(&h));
    fake.update(|s| s.transfer = TransferState::Idle);
    h.run_ok();
    assert_eq!(focused_name(&h), push);
}

#[test]
fn enter_right_after_a_confirmation_opens_confirms_nothing() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    open(&mut h, "Delete project");
    assert_eq!(focused_name(&h), "Cancel");
    press(&mut h, Key::Enter);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    assert!(dialogs(&h).is_empty());
}

#[test]
fn title_bar_clicks_focus_the_window_without_dismissing_the_sheet() {
    let mut h = app(FakeBackend::seeded());
    open(&mut h, "New project");
    h.get_by_label("Project Transfer").click();
    h.run_ok();
    assert_eq!(dialogs(&h).len(), 1);
    h.get_by_label("Settings").click();
    h.run_ok();
    assert_eq!(
        dialogs(&h)[0].accesskit_node().label().as_deref(),
        Some("New project")
    );
    h.get_by_label("Delete project").click();
    h.run_ok();
    assert!(dialogs(&h).is_empty());
}
