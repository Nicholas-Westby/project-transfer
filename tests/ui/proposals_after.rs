//! Where the keyboard is once a sheet that nobody asked for has gone: back
//! where it was, or, when nothing had it, on the project shown. From
//! nowhere, the next Tab would start at the window's first control.

use super::proposals::{settle, with};
use crate::ui_support::a11y::{dialogs, focused_name};
use crate::ui_support::proposals::{self, ONE};
use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, seed, ui_harness};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::UiState;
use project_transfer::notifications::{Kind, Notification, Received};
use project_transfer::proposals::ended::{Ended, How};
use project_transfer::ui::App;

type H = Harness<'static, App>;

fn press(h: &mut H, name: &str, key: Key) {
    h.get_by_label(name).focus();
    h.run_ok();
    h.key_press(key);
    h.run_ok();
}

/// The core took in a decision on all of it.
fn decided(fake: &FakeBackend) {
    fake.update(|s| {
        s.proposals.clear();
        s.proposals_ended.push(Ended {
            id: ONE,
            how: How::Decided,
            too_late: false,
        });
    });
}

const SHOWN: &str = "garden-planner";

#[test]
fn deciding_by_key_leaves_the_keyboard_on_the_project_shown() {
    for (name, key) in [("Accept", Key::Enter), ("Decide later", Key::Escape)] {
        let fake = with(proposals::new_one);
        let mut h = ui_harness(fake.clone());
        settle(&mut h);
        press(&mut h, name, key);
        if key == Key::Enter {
            assert_eq!(fake.actions().len(), 1);
            decided(&fake);
        }
        h.run_ok();
        assert!(dialogs(&h).is_empty(), "{name}");
        let now = focused_name(&h);
        assert!(now.starts_with(SHOWN), "after {name}: {now:?}");
    }
}

fn notify(s: &mut UiState) {
    let item = Received {
        id: uuid::Uuid::from_u128(91),
        from: DESKTOP,
        name: "Desktop Swift Heron".into(),
        at_ms: seed::now_ms(),
        note: Notification {
            kind: Kind::Info,
            subject: "Build".into(),
            message: "Passed".into(),
        },
    };
    std::sync::Arc::make_mut(&mut s.notifications).insert(0, item);
}

/// The inbox counts a proposal put off with the messages, and its button
/// keeps the keyboard as the count changes.
#[test]
fn the_inbox_keeps_the_keyboard_as_its_count_changes() {
    let fake = with(notify);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Inbox. 1 waiting").focus();
    h.run_ok();
    fake.update(proposals::new_one);
    settle(&mut h);
    h.key_press(Key::Escape);
    h.run_ok();
    assert_eq!(focused_name(&h), "Inbox. 2 waiting");
    // Opened again from there, where it then has nothing to show.
    press(&mut h, "Inbox. 2 waiting", Key::Enter);
    settle(&mut h);
    press(&mut h, "Review proposed commands", Key::Enter);
    settle(&mut h);
    press(&mut h, "Accept", Key::Enter);
    decided(&fake);
    h.run_ok();
    assert_eq!(focused_name(&h), "Inbox. 1 waiting");
}

#[test]
fn deciding_by_mouse_leaves_the_keyboard_alone() {
    let fake = with(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    h.get_by_label("Accept").click();
    h.run_ok();
    decided(&fake);
    h.run_ok();
    assert!(dialogs(&h).is_empty());
    assert_eq!(focused_name(&h), "");
}

#[test]
fn what_had_the_keyboard_before_the_sheet_came_gets_it_back() {
    let fake = with(|_| ());
    let mut h = ui_harness(fake.clone());
    h.get_by_label("New project").focus();
    h.run_ok();
    fake.update(proposals::new_one);
    settle(&mut h);
    press(&mut h, "Accept", Key::Enter);
    decided(&fake);
    h.run_ok();
    assert_eq!(focused_name(&h), "New project");
}
