//! Keyboard focus can be seen: a control that takes it draws a mark that
//! stands out from what was there, in every theme.

mod ui_support;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::UiState;
use project_transfer::ui::App;
use ui_support::a11y::takes_focus;
use ui_support::pixels::{THEMES, grab, marked, marked_at};
use ui_support::{FakeBackend, SIZE, build, with_drawings};

type H = Harness<'static, App>;

const PPP: f32 = 2.0;
/// A ring 1.5 points wide round the smallest control is far more than this;
/// a blinking text cursor or a stray edge is less.
const ENOUGH: usize = 120;

fn app(theme: project_transfer::model::ThemeChoice, set: impl FnOnce(&mut UiState)) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.theme = theme;
        set(s);
    });
    let mut h = build(fake, Box::new(ui_support::NoPicker), SIZE, PPP, true);
    h.run_ok();
    h
}

/// With the pointer: a menu opened without it puts the keyboard on its
/// first item at once.
fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

/// Fails unless focus on each of `labels` draws a mark on this screen.
fn shows_focus(tag: &str, h: &mut H, labels: &[&str]) {
    for label in labels {
        let stop = |h: &H| {
            let found = h.query_all_by_label_contains(label).find(takes_focus);
            let node = found.unwrap_or_else(|| panic!("{tag}: nothing to focus named {label}"));
            (node.rect(), node.accesskit_node().id())
        };
        // Settings is longer than the window.
        h.get_by(|n| n.id() == stop(h).1).scroll_to_me();
        h.run_ok();
        let before = grab(h);
        let (rect, id) = stop(h);
        h.get_by(|n| n.id() == id).focus();
        h.run_ok();
        let after = grab(h);
        let n = marked(&before, &after, rect, PPP);
        assert!(
            n >= ENOUGH,
            "{tag}: focus on {label} changed {n} pixels by 3:1 or more, at {rect:?}"
        );
    }
}

#[test]
fn links_and_icon_buttons_show_focus() {
    for (tag, theme) in THEMES {
        let mut h = app(theme, |_| {});
        let stops = [
            "Settings",
            "Help",
            "Sort",
            "Select",
            "Delete project",
            "Star",
        ];
        shows_focus(tag, &mut h, &stops);
        shows_focus(
            tag,
            &mut h,
            &["Desktop Swift Heron, choose a computer", "Activity"],
        );
    }
}

#[test]
fn the_more_button_shows_focus() {
    for (tag, theme) in THEMES {
        let mut h = app(theme, |_| {});
        shows_focus(tag, &mut h, &["More for app"]);
    }
}

#[test]
fn menu_items_show_focus_chosen_or_not() {
    for (tag, theme) in THEMES {
        let mut h = app(theme, |_| {});
        click(&mut h, "Desktop Swift Heron, choose a computer");
        let items = ["Desktop Swift Heron", "Laptop Quiet Finch", "Manage paired"];
        shows_focus(tag, &mut h, &items);
    }
}

#[test]
fn list_headers_show_focus() {
    for (tag, theme) in THEMES {
        let mut h = app(theme, with_drawings);
        shows_focus(tag, &mut h, &["Removed (", "Changed ("]);
        let mut h = app(theme, |_| {});
        click(&mut h, "Settings");
        shows_focus(tag, &mut h, &["The app's own types"]);
    }
}

#[test]
fn the_line_of_a_list_the_keyboard_is_on_shows_a_ring_and_its_ignore() {
    for (tag, theme) in THEMES {
        let mut h = app(theme, |s| {
            s.transfer = project_transfer::core::TransferState::Ready(ui_support::sample_preview(s))
        });
        // The preview opens with the keyboard on it, ringed; the lines are
        // measured against a picture without that ring.
        if let Some(id) = h.ctx.memory(|m| m.focused()) {
            h.ctx.memory_mut(|m| m.surrender_focus(id));
        }
        h.run_ok();
        let before = grab(&mut h);
        let button = |h: &H, name: &str| h.get_by_role_and_label(Role::Button, name).rect();
        let text = ui_support::a11y::line(&h, "README.md").rect();
        let ignore = button(&h, "Ignore README.md in app…");
        let other = button(&h, "Ignore todo.txt in app…");
        // With neither the pointer nor the keyboard on a line, none shows.
        let shown = before.standing_out(ignore, PPP, before.commonest(ignore, PPP));
        assert!(
            shown < ENOUGH / 4,
            "{tag}: {shown} pixels where Ignore… goes"
        );
        h.get_by_role_and_label(Role::List, "Changed").focus();
        h.run_ok();
        let after = grab(&mut h);
        // The preview may have scrolled to show what is under the list:
        // what changed is measured where each thing is now.
        let moved = ui_support::a11y::line(&h, "README.md").rect().top() - text.top();
        let now = |r: egui::Rect| r.translate(egui::vec2(0.0, moved));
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
    }
}
