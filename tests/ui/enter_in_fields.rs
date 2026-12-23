//! Enter in a field of one line does what the field is for, once, and
//! leaves the keyboard there. egui takes it off the field and gives it to
//! nothing, so the next Tab started at the top of the window or the sheet.

use super::chains::click;
use crate::ui_support::a11y::{dialogs, focused_name, name};
use crate::ui_support::{FakeBackend, open_computers, ui_harness};
use egui::accesskit::Role;
use egui::{Event, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::ui::{App, Sheet};
use std::path::PathBuf;

type H = Harness<'static, App>;

const ADDRESS: &str = "Address of the other computer";

fn put(h: &mut H, field: &str) {
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run_ok();
    assert_eq!(focused_name(h), field);
}

/// The fields of the sheet in front, by name.
fn fields(h: &H) -> Vec<String> {
    let sheets = dialogs(h);
    let front = sheets.last().expect("a sheet");
    let all = front.query_all_by_role(Role::TextInput);
    all.map(|n| name(&n)).collect()
}

#[test]
fn enter_leaves_the_keyboard_in_the_field() {
    for ways in [
        &["Settings"][..],
        &["Settings", "Ignore list"],
        &["Settings", "Ignore list", "Add condition"],
        &["Settings", "Advanced"],
        &["Settings", "Advanced", "Add a type"],
        &["Add command"],
        &["Add command", "Chain"],
        &["Organize"],
        &["Scratchpad"],
    ] {
        let mut h = ui_harness(FakeBackend::seeded());
        h.run_ok();
        for way in ways {
            click(&mut h, way);
        }
        let all = fields(&h);
        assert!(!all.is_empty(), "{ways:?} has no field");
        for field in all {
            put(&mut h, &field);
            h.key_press(Key::Enter);
            h.run_ok();
            assert_eq!(focused_name(&h), field, "after Enter in {ways:?}");
        }
    }
}

/// A key held down says Enter again and again.
#[test]
fn an_address_is_sent_once_however_long_enter_is_held() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_computers(&mut h);
    put(&mut h, ADDRESS);
    h.get_by_role_and_label(Role::TextInput, ADDRESS)
        .type_text("192.168.1.20");
    h.run_ok();
    for _ in 0..3 {
        // egui itself tells the first press from the ones that follow.
        h.input_mut().events.push(Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        h.step();
    }
    h.key_up(Key::Enter);
    h.run_ok();
    let sent = vec![Action::AddByAddress("192.168.1.20".into())];
    assert_eq!(fake.actions(), sent);
    assert_eq!(focused_name(&h), ADDRESS);
}

#[test]
fn enter_creates_the_new_project_and_not_as_its_sheet_opens() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let folder = PathBuf::from("/Users/jdoe/Dev/greenhouse");
    // As when Enter on New project, or in the folder dialog, opened it.
    h.key_down(Key::Enter);
    h.state_mut().view.sheet = Sheet::NewProject {
        name: "greenhouse".into(),
        folder: folder.clone(),
    };
    h.run_ok();
    h.key_up(Key::Enter);
    h.run_ok();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    assert_eq!(focused_name(&h), "Name of the project");
    h.key_press(Key::Enter);
    h.run_ok();
    let name = "greenhouse".into();
    assert_eq!(fake.actions(), [Action::CreateProject { name, folder }]);
}
