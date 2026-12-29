//! Keyboard focus can be seen: a control that takes it draws a mark that
//! stands out from what was there, in every theme.
//!
//! Each test builds one window and shows it in each look in turn, as its
//! user does from Settings: setting a window up costs more than all of its
//! checks. A check draws only the control and what is round it, first with
//! the keyboard on nothing, so a ring that leaves a control nearby counts
//! for nothing, then with the keyboard on the control.

use crate::ui_support::a11y::{focused_name, takes_focus};
use crate::ui_support::parts::grab_near;
use crate::ui_support::pixels::{MARK, each_look, marked, marked_at, ratio};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, with_drawings};
use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{TransferState, UiState, UpdateState};
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

const PPP: f32 = 2.0;
/// A ring 1.5 points wide round the smallest control is far more than this;
/// a blinking text cursor or a stray edge is less.
const ENOUGH: usize = 120;
/// What a check reads round a control: `marked` looks 8 points out.
const ROUND: f32 = 9.0;

/// A window over the seed with `set`.
fn window(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, PPP, true);
    h.run_ok();
    (fake, h)
}

/// With the pointer: a menu opened without it puts the keyboard on its
/// first item at once.
fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

fn nothing_focused(h: &mut H) {
    if let Some(id) = h.ctx.memory(|m| m.focused()) {
        h.ctx.memory_mut(|m| m.surrender_focus(id));
    }
}

/// Fails unless focus on each of `labels` draws a mark on this screen.
fn shows_focus(tag: &str, h: &mut H, labels: &[&str]) {
    for label in labels {
        let (n, rect) = focus_marks(tag, h, label);
        assert!(
            n >= ENOUGH,
            "{tag}: focus on {label} changed {n} pixels by 3:1 or more, at {rect:?}"
        );
    }
}

/// How many pixels putting the keyboard on `label` changes by 3:1 or
/// more, round it, and where it is. The control named `label` if there is
/// one, else the first whose name has it in: the chosen computer's menu
/// item, not the button that opens the menu and names it too.
fn focus_marks(tag: &str, h: &mut H, label: &str) -> (usize, Rect) {
    let stop = |h: &H| {
        let exact = h.query_all_by_label(label).find(takes_focus);
        let found = exact.or_else(|| h.query_all_by_label_contains(label).find(takes_focus));
        let node = found.unwrap_or_else(|| panic!("{tag}: nothing to focus named {label}"));
        (node.rect(), node.accesskit_node().id())
    };
    nothing_focused(h);
    // Settings is longer than the window.
    let id = stop(h).1;
    h.get_by(|n| n.id() == id).scroll_to_me();
    h.run_ok();
    let (rect, id) = stop(h);
    let before = grab_near(h, rect.expand(ROUND));
    h.get_by(|n| n.id() == id).focus();
    h.run_ok();
    let after = grab_near(h, rect.expand(ROUND));
    (marked(&before, &after, rect, PPP), rect)
}

#[test]
fn links_and_icon_buttons_show_focus() {
    let (fake, mut h) = window(|_| {});
    each_look(&fake, &mut h, |tag, _, h| {
        let stops = [
            "Settings",
            "Help",
            "Sort",
            "Select",
            "Delete project",
            "Star",
            "Desktop Swift Heron, choose a computer",
            "Activity",
        ];
        shows_focus(tag, h, &stops);
    });
}

/// A ring along its edge, in the colour of its text, would be lost on a
/// ground like that, and the button would only look smaller.
#[test]
fn a_main_button_shows_focus_and_keeps_its_size() {
    let (fake, mut h) = window(|_| {});
    each_look(&fake, &mut h, |tag, _, h| {
        let label = "Push to Desktop Swift Heron";
        let edge = |h: &mut H| {
            let top = h.get_by_label(label).rect().center_top();
            let part = Rect::from_center_size(top + vec2(0.0, 0.5), vec2(40.0, 1.0));
            grab_near(h, part).commonest(part, PPP)
        };
        nothing_focused(h);
        h.run_ok();
        let rest = edge(h);
        shows_focus(tag, h, &[label]);
        let apart = ratio(rest, edge(h));
        assert!(apart < MARK, "{tag}: its edge changed by {apart:.1}:1");
    });
}

/// One that turned itself off keeps the keyboard, and still shows it.
#[test]
fn a_button_that_went_off_under_the_keyboard_shows_focus() {
    let (fake, mut h) = window(|s| s.update = UpdateState::Checking);
    click(&mut h, "Settings");
    let label = "Check for updates";
    each_look(&fake, &mut h, |tag, _, h| {
        nothing_focused(h);
        h.get_by_label(label).scroll_to_me();
        h.run_ok();
        let rect = h.get_by_label(label).rect();
        let before = grab_near(h, rect.expand(ROUND));
        fake.update(|s| s.update = UpdateState::Ready);
        h.run_ok();
        h.get_by_label(label).focus();
        h.run_ok();
        fake.update(|s| s.update = UpdateState::Checking);
        h.run_ok();
        assert_eq!(focused_name(h), label);
        let n = marked(&before, &grab_near(h, rect.expand(ROUND)), rect, PPP);
        assert!(n >= ENOUGH, "{tag}: the keyboard changed {n} pixels");
    });
}

#[test]
fn the_more_button_shows_focus() {
    let (fake, mut h) = window(|_| {});
    each_look(&fake, &mut h, |tag, _, h| {
        shows_focus(tag, h, &["More for app"]);
    });
}

#[test]
fn menu_items_show_focus_chosen_or_not() {
    let (fake, mut h) = window(|_| {});
    each_look(&fake, &mut h, |tag, _, h| {
        click(h, "Desktop Swift Heron, choose a computer");
        let items = ["Desktop Swift Heron", "Laptop Quiet Finch", "Manage paired"];
        shows_focus(tag, h, &items);
        // Shut, to open again in the next look.
        h.key_press(egui::Key::Escape);
        h.run_ok();
    });
}

#[test]
fn list_headers_show_focus() {
    let (fake, mut h) = window(with_drawings);
    each_look(&fake, &mut h, |tag, _, h| {
        shows_focus(tag, h, &["Removed there (", "Changed ("]);
    });
    let (fake, mut h) = window(|_| {});
    click(&mut h, "Settings");
    click(&mut h, "Advanced");
    each_look(&fake, &mut h, |tag, _, h| {
        shows_focus(tag, h, &["The app's own types"]);
    });
}

/// Focus shows on every card, chosen or not, and the ring round the
/// chosen card stands clear of its accent outline: focus changes as many
/// pixels round it as round a card not chosen.
#[test]
fn theme_cards_show_focus_chosen_or_not_and_as_much_on_the_chosen() {
    let mut short = Vec::new();
    let (fake, mut h) = window(|_| {});
    click(&mut h, "Settings");
    each_look(&fake, &mut h, |tag, theme, h| {
        let chosen = theme.name();
        let other = if chosen == "Dark" { "Light" } else { "Dark" };
        let mut counts = Vec::new();
        for card in [chosen, other, "Cartoon", "Match system"] {
            if counts.iter().any(|(c, _)| *c == card) {
                continue;
            }
            let (n, rect) = focus_marks(tag, h, card);
            assert!(
                n >= ENOUGH,
                "{tag}: focus on {card} changed {n} pixels by 3:1 or more, at {rect:?}"
            );
            counts.push((card, n));
        }
        let (on_chosen, on_other) = (counts[0].1, counts[1].1);
        println!("{tag}: {on_chosen} round the chosen card, {on_other} round {other}");
        if on_chosen * 10 < on_other * 9 {
            short.push(format!("{tag}: {on_chosen} against {on_other}"));
        }
    });
    assert!(
        short.is_empty(),
        "focus changed fewer pixels round the chosen card: {short:?}"
    );
}

#[test]
fn the_line_of_a_list_the_keyboard_is_on_shows_a_ring_and_its_ignore() {
    let (fake, mut h) =
        window(|s| s.transfer = TransferState::Ready(crate::ui_support::sample_preview(s)));
    each_look(&fake, &mut h, |tag, _, h| {
        // The preview opens with the keyboard on it, ringed, and it stays
        // on its list from the last look: the lines are measured against
        // a picture without that ring.
        nothing_focused(h);
        h.run_ok();
        let button = |h: &H, name: &str| h.get_by_role_and_label(Role::Button, name).rect();
        let text = crate::ui_support::a11y::line(h, "README.md").rect();
        let ignore = button(h, "Ignore README.md in app…");
        let other = button(h, "Ignore todo.txt in app…");
        let all = |f: &dyn Fn(Rect) -> Rect| f(text).union(f(ignore)).union(f(other));
        let before = grab_near(h, all(&|r| r.expand(ROUND)));
        // With neither the pointer nor the keyboard on a line, none shows.
        let shown = before.standing_out(ignore, PPP, before.commonest(ignore, PPP));
        assert!(
            shown < ENOUGH / 4,
            "{tag}: {shown} pixels where Ignore… goes"
        );
        h.get_by_role_and_label(Role::List, "Changed").focus();
        h.run_ok();
        // The preview may have scrolled to show what is under the list:
        // what changed is measured where each thing is now.
        let moved = crate::ui_support::a11y::line(h, "README.md").rect().top() - text.top();
        let now = |r: Rect| r.translate(egui::vec2(0.0, moved));
        let after = grab_near(h, all(&|r| now(r).expand(ROUND)));
        let ring = marked_at(&before, &after, text, now(text), PPP);
        assert!(
            ring >= ENOUGH,
            "{tag}: {ring} pixels round the line changed"
        );
        let word = marked_at(&before, &after, ignore, now(ignore), PPP);
        assert!(
            word >= ENOUGH,
            "{tag}: {word} pixels of its Ignore… changed"
        );
        // Only that line's: the others show theirs under the pointer.
        let none = marked_at(&before, &after, other, now(other), PPP);
        assert_eq!(none, 0, "{tag}: another line's Ignore… shows");
    });
}
