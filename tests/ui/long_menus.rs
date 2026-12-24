//! A menu can hold more than the window is high: the types of an input,
//! its user's own after the app's; the groups of a project; the computers
//! this one is paired with. It scrolls then, and whatever the keyboard comes
//! to is in sight.

use super::chains::click;
use super::compact::H;
use super::organize::group;
use crate::ui_support::a11y::{focused, name};
use crate::ui_support::remote::HOOKS;
use crate::ui_support::typed::{ticket, typed, with_release};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, buttons};
use egui::{Key, Pos2, Rect};
use egui_kittest::kittest::Queryable;
use project_transfer::input_types::BUILTINS;
use project_transfer::model::groups::Row;
use std::collections::HashSet;
use std::sync::Arc;
use uuid::Uuid;

/// The usual window, the smallest, and that at 150% and 200% text.
const SIZES: [[f32; 2]; 4] = [SIZE, [900.0, 600.0], [600.0, 400.0], [450.0, 300.0]];

fn window(fake: Arc<FakeBackend>, size: [f32; 2]) -> H {
    build(fake, Box::new(NoPicker), size, 1.0, false)
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// Opens the menu of the button `of` and goes down its first `n` items.
fn walk(h: &mut H, size: [f32; 2], of: &str, n: usize) {
    h.get_by_label(of).focus();
    h.run_ok();
    press(h, Key::Enter);
    let window = Rect::from_min_size(Pos2::ZERO, size.into());
    let mut seen = HashSet::new();
    for _ in 0..n {
        let on = focused(h).expect("the menu has the keyboard");
        let (called, at) = (name(&on), on.rect());
        assert!(window.contains_rect(at), "{called} at {at:?} in {size:?}");
        seen.insert(called);
        press(h, Key::ArrowDown);
    }
    assert_eq!(seen.len(), n, "{seen:?}");
}

#[test]
fn every_type_of_an_input_can_be_seen() {
    for size in SIZES {
        let (fake, _) = with_release("echo $INPUT_COUNT", vec![typed("INPUT_COUNT", "text")]);
        fake.update(|s| s.me.input_types = vec![ticket()]);
        let mut h = window(fake, size);
        buttons(&h, "Edit").last().unwrap().click_accesskit();
        h.run_ok();
        walk(&mut h, size, "Type of Count: Any text", BUILTINS.len() + 1);
    }
}

#[test]
fn every_group_a_command_can_move_to_can_be_seen() {
    for size in SIZES {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            let order = s.me.command_order.entry(s.projects[0].id).or_default();
            order.groups = (0..24)
                .map(|n| group(&format!("Kept {n}"), n, &[]))
                .collect();
            order.groups[0].rows = vec![Row::Here(HOOKS)];
        });
        let mut h = window(fake, size);
        click(&mut h, "Organize");
        walk(&mut h, size, "Move to… for Install git hooks", 24);
    }
}

#[test]
fn every_paired_computer_can_be_seen() {
    for size in SIZES {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            for n in 0..24 {
                let mut p = s.peers[0].clone();
                (p.peer.id, p.peer.name) = (Uuid::from_u128(700 + n), format!("Attic {n}"));
                s.peers.push(p);
            }
        });
        let mut h = window(fake, size);
        walk(&mut h, size, "Desktop Swift Heron, choose a computer", 25);
    }
}
