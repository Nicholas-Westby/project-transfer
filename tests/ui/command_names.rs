//! Where something gets its name, it is held to what other computers show
//! of one. The sheets that name a command or a chain say so under the field,
//! and a longer name that is there already stays until its user edits it.

use super::chains::{click, enter};
use super::commands;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::chains::with_release;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Invalid, Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::ui::{App, Backend, Sheet};

type Window = Harness<'static, App>;

const WHY: &str = "The name is over 100 characters. Give it a shorter one.";
const KEPT: &str = "Other computers show only the first 100 characters of this name.";

fn long(n: usize) -> String {
    "n".repeat(n)
}

/// Whether the sheet's button `save` is off, and `field` marked as wrong
/// with the reason said at once: both or neither.
fn refused(h: &Window, field: &str, save: &str) -> bool {
    let field = h.get_by_role_and_label(Role::TextInput, field);
    let marked = field.accesskit_node().data().invalid() == Some(Invalid::True);
    let mut said = h.query_all_by_label(WHY);
    let said = said.any(|n| n.accesskit_node().live() == Live::Assertive);
    let save = h.get_all_by_role_and_label(Role::Button, save).last();
    let off = save.unwrap().accesskit_node().is_disabled();
    assert_eq!((marked, said), (off, off));
    off
}

fn one_letter_less(h: &mut Window, field: &str) {
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run_ok();
    h.key_press(egui::Key::End);
    h.key_press(egui::Key::Backspace);
    h.run_ok();
}

#[test]
fn a_new_command_is_saved_once_its_name_is_short_enough() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Add command");
    enter(&mut h, "Command", "make");
    enter(&mut h, "Label", &long(101));
    assert!(refused(&h, "Label", "Add command"));
    one_letter_less(&mut h, "Label");
    assert!(!refused(&h, "Label", "Add command"));
    click(&mut h, "Add command");
    let garden = fake.snapshot().projects[0].id;
    let text = CommandText::new(long(100), "make");
    assert_eq!(fake.actions(), [Action::AddCommand(garden, text)]);
}

#[test]
fn a_chains_name_is_held_to_the_same() {
    let fake = FakeBackend::seeded();
    fake.update(|s| with_release(s, &[]));
    let mut h = ui_harness(fake);
    click(&mut h, "Edit Release");
    enter(&mut h, "Chain name", &long(101));
    assert!(refused(&h, "Chain name", "Save chain"));
    one_letter_less(&mut h, "Chain name");
    assert!(!refused(&h, "Chain name", "Save chain"));
}

#[test]
fn a_longer_name_stays_until_it_is_edited() {
    let fake = FakeBackend::seeded();
    let old = long(120);
    fake.update(|s| s.projects[0].commands[0].label = old.clone());
    let mut h = ui_harness(fake.clone());
    click(&mut h, &format!("Edit {old}"));
    h.get_by_label(KEPT);
    assert!(!refused(&h, "Label", "Save command"));
    one_letter_less(&mut h, "Label");
    assert!(refused(&h, "Label", "Save command"));
    assert!(h.query_by_label(KEPT).is_none());
    // Back as it was, and something else changed.
    enter(&mut h, "Label", &old);
    enter(&mut h, "Command", "npm ci");
    click(&mut h, "Save command");
    let actions = fake.actions();
    let [Action::EditCommand(_, _, text)] = &actions[..] else {
        panic!("{actions:?}")
    };
    assert_eq!((&text.label, text.line.as_str()), (&old, "npm ci"));
}

#[test]
fn a_shared_commands_own_sheet_does_the_same() {
    let fake = commands::with_release();
    fake.update(|s| s.shared_commands[0].label = long(120));
    let mut h = ui_harness(fake);
    click(&mut h, "Add command");
    click(&mut h, "Shared commands");
    click(&mut h, &format!("Edit shared command {}", long(120)));
    h.get_by_label(KEPT);
    assert!(!refused(&h, "Label", "Save shared command"));
    one_letter_less(&mut h, "Label");
    assert!(refused(&h, "Label", "Save shared command"));
}

#[test]
fn a_new_projects_name_is_held_to_the_same() {
    let mut h = ui_harness(FakeBackend::seeded());
    let (name, folder) = (long(101), "/work/app".into());
    h.state_mut().view.sheet = Sheet::NewProject { name, folder };
    h.run_ok();
    assert!(refused(&h, "Name of the project", "Create project"));
    one_letter_less(&mut h, "Name of the project");
    assert!(!refused(&h, "Name of the project", "Create project"));
}

/// The fields in place of a title have no room to say so: they take no more.
#[test]
fn a_title_takes_no_more_than_other_computers_show_of_it() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let garden = fake.snapshot().projects[0].id;
    click(&mut h, "garden-planner, rename project");
    enter(&mut h, "Name of the project", &long(120));
    h.key_press(egui::Key::Enter);
    h.run_ok();
    click(&mut h, "Studio Amber Otter, rename this computer");
    enter(&mut h, "Name of this computer", &long(120));
    h.key_press(egui::Key::Enter);
    h.run_ok();
    let named = [
        Action::RenameProject(garden, long(100)),
        Action::Rename(long(100)),
    ];
    assert_eq!(fake.actions(), named);
}

/// A name from before the limit. What was typed stays, to be made shorter:
/// the activity says why it won't do.
#[test]
fn a_title_that_is_still_too_long_stays_open() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.projects[0].name = long(120);
        s.me.name = long(130);
    });
    let mut h = ui_harness(fake.clone());
    let garden = fake.snapshot().projects[0].id;
    for (open, field, tried) in [
        (
            format!("{}, rename project", long(120)),
            "Name of the project",
            Action::RenameProject(garden, long(119)),
        ),
        (
            format!("{}, rename this computer", long(130)),
            "Name of this computer",
            Action::Rename(long(129)),
        ),
    ] {
        click(&mut h, &open);
        one_letter_less(&mut h, field);
        h.key_press(egui::Key::Enter);
        h.run_ok();
        assert_eq!(fake.actions().last(), Some(&tried));
        let typed = h.get_by_role_and_label(Role::TextInput, field);
        let (Action::RenameProject(_, name) | Action::Rename(name)) = tried else {
            unreachable!()
        };
        assert_eq!(typed.accesskit_node().value(), Some(name));
        assert!(typed.accesskit_node().is_focused());
        h.key_press(egui::Key::Escape);
        h.run_ok();
        h.get_by_label(&open);
    }
    assert_eq!(fake.actions().len(), 2);
}

/// So the next Tab goes on from there, not from the top of the window.
#[test]
fn a_key_that_closes_a_title_leaves_the_keyboard_on_it() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.run_ok();
    for key in [egui::Key::Enter, egui::Key::Escape] {
        for (title, field) in [
            ("garden-planner, rename project", "Name of the project"),
            (
                "Studio Amber Otter, rename this computer",
                "Name of this computer",
            ),
        ] {
            h.get_by_label(title).focus();
            h.run_ok();
            // Held down for a while, which must not close it again.
            for _ in 0..3 {
                h.key_down(egui::Key::Enter);
                h.step();
            }
            h.key_up(egui::Key::Enter);
            h.run_ok();
            assert_eq!(focused_name(&h), field);
            h.key_press(key);
            h.run_ok();
            assert!(h.query_by_label(field).is_none(), "{key:?}");
            assert_eq!(focused_name(&h), title, "after {key:?}");
        }
    }
}

/// Enter and Escape aren't the only ways out: the keyboard goes on from a
/// title as from any field, and a click elsewhere leaves it too.
#[test]
fn a_title_is_kept_when_the_keyboard_or_the_pointer_leaves_it() {
    for by_key in [true, false] {
        let fake = FakeBackend::seeded();
        let mut h = ui_harness(fake.clone());
        let garden = fake.snapshot().projects[0].id;
        let leave = |h: &mut Window| {
            match by_key {
                true => h.key_press(egui::Key::Tab),
                false => h.get_by_label("Not transferred yet.").click(),
            }
            h.run_ok();
        };
        fake.update(|s| s.projects[0].last_transfer = None);
        h.run_ok();
        click(&mut h, "garden-planner, rename project");
        enter(&mut h, "Name of the project", "garden");
        leave(&mut h);
        assert!(h.query_by_label("Name of the project").is_none());
        click(&mut h, "Studio Amber Otter, rename this computer");
        enter(&mut h, "Name of this computer", "Studio");
        leave(&mut h);
        assert!(h.query_by_label("Name of this computer").is_none());
        let named = [
            Action::RenameProject(garden, "garden".into()),
            Action::Rename("Studio".into()),
        ];
        assert_eq!(fake.actions(), named, "by key: {by_key}");
    }
}
