//! A sheet opened with the pointer on top of another: once it closes, the
//! sheet under it stays where the person left it, scrolled as it was.

use crate::ui_support::a11y::{focused_name, in_dialog, nodes};
use crate::ui_support::{FakeBackend, NoPicker, build};
use egui::accesskit::Role;
use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, TouchPhase, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

type H = Harness<'static, App>;

pub(super) fn wheel(h: &mut H, at: Pos2, dy: f32) {
    h.hover_at(at);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_ok();
}

fn top_of(h: &H, label: &str) -> f32 {
    h.get_by_role_and_label(Role::Button, label).rect().top()
}

/// Clicks the button `label` inside the sheet `title`.
fn click_in(h: &mut H, title: &str, label: &str) {
    let found = nodes(h)
        .into_iter()
        .filter(|n| n.accesskit_node().label().as_deref() == Some(label))
        .find(|n| in_dialog(n, title))
        .unwrap_or_else(|| panic!("no {label} in {title}"));
    found.click();
    h.run_ok();
}

/// The pointer moves a little, a frame each time, as a hand does.
fn settle(h: &mut H, at: Pos2) {
    for i in 0..4 {
        h.hover_at(at + vec2(i as f32, 0.0));
        h.run_ok();
    }
}

#[test]
fn settings_stay_put_once_a_type_editor_opened_by_pointer_closes() {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [900.0, 600.0],
        1.0,
        false,
    );
    h.run_ok();
    let mid = Pos2::new(450.0, 300.0);
    h.get_by_role_and_label(Role::Button, "Settings").click();
    h.run_ok();
    h.get_by_label("Advanced").click();
    h.run_ok();
    settle(&mut h, mid);
    // Advanced has its own scroll position. Scroll just far enough to see the button.
    for _ in 0..30 {
        if top_of(&h, "Add a type") < 350.0 {
            break;
        }
        wheel(&mut h, mid, -60.0);
    }
    let before = top_of(&h, "Add a type");
    h.get_by_role_and_label(Role::Button, "Add a type").click();
    h.run_ok();
    settle(&mut h, mid);
    click_in(&mut h, "New input type", "Cancel");
    settle(&mut h, mid);
    let after = top_of(&h, "Add a type");
    // Settings bring the input types' heading back to the top as their
    // editor closes, as they always did: that may move it by a point.
    assert!(
        (after - before).abs() < 2.0,
        "Settings moved: 'Add a type' was at y {before}, now {after}"
    );
}

#[test]
fn computers_stay_put_once_an_unpair_question_opened_by_pointer_closes() {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [733.0, 480.0],
        1.0,
        false,
    );
    h.run_ok();
    let mid = Pos2::new(366.0, 240.0);
    h.get_by_role(Role::ComboBox).click();
    h.run_ok();
    h.get_by_label("Manage paired computers…").click();
    h.run_ok();
    settle(&mut h, mid);
    for _ in 0..10 {
        wheel(&mut h, mid, -200.0);
    }
    let label = "Unpair Laptop Quiet Finch";
    let before = top_of(&h, label);
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_ok();
    settle(&mut h, mid);
    click_in(&mut h, "Unpair Laptop Quiet Finch?", "Cancel");
    settle(&mut h, mid);
    let after = top_of(&h, label);
    assert!(
        (after - before).abs() < 1.0,
        "Computers moved: '{label}' was at y {before}, now {after}"
    );
}

#[test]
fn settings_give_the_keyboard_back_to_add_a_type_once_its_editor_closes() {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [900.0, 600.0],
        1.0,
        false,
    );
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Settings").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    h.run_ok();
    h.get_by_label("Advanced").click_accesskit();
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Add a type").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    for _ in 0..3 {
        h.run_ok();
    }
    let first = "Name of the type";
    assert_eq!(focused_name(&h), first);
    h.key_press(egui::Key::Tab);
    h.run_ok();
    assert_ne!(focused_name(&h), first);
    h.key_press(egui::Key::Escape);
    for _ in 0..3 {
        h.run_ok();
    }
    assert_eq!(focused_name(&h), "Add a type");
    // Opened again, the editor starts at its first field again.
    h.key_press(egui::Key::Enter);
    for _ in 0..3 {
        h.run_ok();
    }
    assert_eq!(focused_name(&h), first);
}
