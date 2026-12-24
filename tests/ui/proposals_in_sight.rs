//! What a proposal's item says has to be on the window for it to count as
//! read: opening one brings it there, whatever else folds, and its second
//! runs only while some of it shows.

use super::proposals::with;
use super::proposals_batch::{heading, off};
use super::proposals_low::shows;
use super::proposals_race::timed_at;
use super::sheet_stack::wheel;
use crate::ui_support::SIZE;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::proposals::{self, ONE, proposal, tag_release};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::UiState;
use project_transfer::proposals::What;
use project_transfer::ui::App;

type H = Harness<'static, App>;

const LOWEST: [f32; 2] = [450.0, 300.0];

/// Two new commands, of which the one at `long` has 120 lines.
fn two(s: &mut UiState, long: usize) {
    let named = |(at, name): (usize, &str)| {
        let mut item = tag_release();
        if let What::New(n) = &mut item.what {
            n.label = name.into();
            n.types = Vec::new();
            n.line = match at == long {
                true => (1..=120).map(|i| format!("echo line {i}\n")).collect(),
                false => "echo short".into(),
            };
        }
        item
    };
    let items = ["First", "Second"].into_iter().enumerate().map(named);
    s.proposals.push(proposal(ONE, items.collect()));
}

/// With the first item read: in the lowest window it comes after the
/// introduction, which fills the sheet there.
fn opened(long: usize, size: [f32; 2]) -> H {
    let mut h = timed_at(&with(|s| two(s, long)), size);
    h.run_steps(5);
    let first = heading(&h, 1);
    h.get_by_label(&first).focus();
    h.run_steps(30);
    h
}

/// The long one over it folds, which takes the rest of the sheet along.
#[test]
fn an_item_opened_from_its_heading_comes_into_view() {
    for size in [SIZE, LOWEST] {
        let mut h = opened(0, size);
        let second = heading(&h, 2);
        h.get_by_label(&second).focus();
        h.run_steps(3);
        assert_eq!(shows(&h, &second), 1.0, "{size:?}: before it opens");
        h.key_press(Key::Enter);
        h.run_steps(5);
        let second = heading(&h, 2);
        assert_eq!(focused_name(&h), second);
        assert_eq!(shows(&h, &second), 1.0, "{size:?}: its heading");
        let under = h.get_by_label(&second).rect().bottom();
        let room = h.get_by_label("Decide later").rect().top() - under;
        assert!(room > 50.0, "{size:?}: {room} for what it says");
        // Folded by the key, it stays where the keyboard is.
        h.key_press(Key::Enter);
        h.run_steps(5);
        assert_eq!(shows(&h, &heading(&h, 2)), 1.0, "{size:?}: folded");
    }
}

/// Accept all would accept what was never on the window.
#[test]
fn an_item_out_of_sight_does_not_count_as_read() {
    let mut h = opened(1, LOWEST);
    let second = heading(&h, 2);
    h.get_by_label(&second).click_accesskit();
    h.run_steps(4);
    let middle = h.ctx.content_rect().center();
    let to = |h: &mut H, dy: f32| {
        wheel(h, middle, dy);
        h.run_steps(2);
    };
    to(&mut h, -9_000.0);
    assert_eq!(shows(&h, "Accept all"), 1.0);
    h.run_steps(60);
    assert!(off(&h, "Accept all"), "none of it has shown for a second");
    h.get_by_label("Accept all turns on once item 2 has shown for a second.");
    // Back to its text.
    to(&mut h, 600.0);
    assert!(off(&h, "Accept all"), "its second starts now");
    h.run_steps(25);
    assert!(!off(&h, "Accept all"));
    // It has been read then, wherever the sheet is.
    to(&mut h, -9_000.0);
    h.run_steps(30);
    assert!(!off(&h, "Accept all"));
}

/// The introduction fills the sheet there, so the item starts out of sight.
/// Tab alone goes on to it, and then to its Accept.
#[test]
fn one_item_is_read_and_accepted_by_keyboard_in_the_lowest_window() {
    let mut h = timed_at(&with(proposals::new_one), LOWEST);
    h.run_steps(40);
    assert!(off(&h, "Accept"), "nothing of it has shown");
    h.get_by_label("Accept turns on once what it accepts has shown for a second.");
    for _ in 0..12 {
        if focused_name(&h) == "Accept" {
            break;
        }
        h.key_press(Key::Tab);
        h.run_steps(25);
    }
    assert_eq!(focused_name(&h), "Accept");
    assert_eq!(shows(&h, "Accept"), 1.0);
}

/// Settings gives way to a proposal that waited, and what opened Settings
/// gets the keyboard back once that is put off.
#[test]
fn a_proposal_after_another_sheet_leads_back_to_what_opened_that_one() {
    let fake = crate::ui_support::FakeBackend::seeded();
    let mut h = timed_at(&fake, SIZE);
    h.run_steps(3);
    h.get_by_label("Settings").focus();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
    fake.update(proposals::new_one);
    h.run_steps(5);
    h.key_press(Key::Escape);
    h.run_steps(5);
    h.get_by_label("Decide later");
    h.key_press(Key::Escape);
    h.run_steps(5);
    assert!(h.query_by_label("Decide later").is_none());
    assert_eq!(focused_name(&h), "Settings");
}
