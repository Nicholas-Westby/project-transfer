//! A command's row takes as many lines as its parts need: what can be done
//! with it is whole and in the list at any width, and so is a badge, and
//! enough of the script shows to tell it by.

use super::chains::click;
use super::compact::{H, window};
use crate::ui_support::a11y::{dialogs, name, nodes};
use crate::ui_support::compact::crowded;
use egui::accesskit::Role;
use egui::{Rect, Vec2, vec2};
use egui_kittest::Node;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::model::CommandView;

/// The smallest window at 125%, 150% and 200% text.
const SMALLEST: [Vec2; 3] = [vec2(720.0, 480.0), vec2(600.0, 400.0), vec2(450.0, 300.0)];

/// Less of a script than this could be any of them.
const TELLING: f32 = 100.0;

/// No badge and no button is as wide as this, only what fills its line.
const FILLS: f32 = 400.0;

/// egui lets a text that wraps be half a point wider than its room, and
/// rounds that to a whole one.
const ROUNDED: f32 = 1.0;

struct Part {
    role: Role,
    said: String,
    rect: Rect,
}

/// The texts and controls of the rows, in reading order: those of the sheet
/// with one open, or else of the project's own list.
fn parts(h: &H) -> Vec<Part> {
    let sheet = dialogs(h).pop();
    let within = |n: &Node<'_>| match &sheet {
        Some(d) => n.accesskit_node().is_descendant_of(&d.accesskit_node()),
        None => true,
    };
    let first = if sheet.is_some() {
        "API token"
    } else {
        "1 · Frequent commands"
    };
    let after = nodes(h).into_iter().filter(within);
    let rows = after.skip_while(|n| !name(n).contains(first));
    let shown = |n: &Node<'_>| {
        let part = matches!(n.accesskit_node().role(), Role::Button | Role::Label);
        part && !name(n).is_empty()
    };
    // The sheet's own button is over the rows that are scrolled out of it.
    let more = |n: &Node<'_>| name(n) != "Folders" && name(n) != "Close";
    rows.take_while(more)
        // What only holds others has no place of its own.
        .filter(shown)
        // The words on a run take its room before a line of their own.
        .filter(|n| !name(n).starts_with("git config core.hooksPath"))
        .map(|n| Part {
            role: n.accesskit_node().role(),
            said: name(&n),
            rect: n.rect(),
        })
        .collect()
}

/// Where the project's list ends at the right, as the box for its
/// description does.
fn edge(h: &H) -> f32 {
    let mut boxes = h.get_all_by_role_and_label(Role::TextInput, "Description");
    boxes.next().unwrap().rect().right()
}

/// Fails if a part of the list ends past `edge` or is over another one, or
/// if a control is cut or a text cut to less than it takes to tell it.
/// `whole` is the same list in a wide window.
fn fits(all: &[Part], whole: &[Part], edge: f32, when: &str) {
    let said = |all: &[Part]| all.iter().map(|p| p.said.clone()).collect::<Vec<_>>();
    assert_eq!(said(all), said(whole), "{when}");
    for (n, (p, w)) in all.iter().zip(whole).enumerate() {
        let (what, r) = (&p.said, p.rect);
        let past = r.right() > edge + ROUNDED;
        assert!(!past, "{what} {when}: {r:?} past {edge}");
        for o in &all[n + 1..] {
            let both = r.intersect(o.rect);
            let clear = both.width() <= 0.0 || both.height() <= 0.0;
            assert!(clear, "{what} and {} {when}: {r:?}, {:?}", o.said, o.rect);
        }
        // More than one line of it, and so all of it.
        let goes_on = r.height() > w.rect.height() + 1.0;
        let all_of_it = w.rect.width();
        // A script gives way to the rest, and a name in the compact view,
        // which fills its line, to the end of that.
        let gives_way = p.role == Role::Label || all_of_it > FILLS;
        let enough = match gives_way {
            true => all_of_it.min(TELLING),
            false => all_of_it,
        };
        let cut = !goes_on && r.width() < enough - ROUNDED;
        assert!(!cut, "{what} {when}: {} of {all_of_it}", r.width());
    }
}

fn no_sideways_bar(h: &H, when: &str) {
    let bars = nodes(h).into_iter();
    let bars = bars.filter(|n| n.accesskit_node().role() == Role::ScrollBar);
    let flat: Vec<Rect> = bars
        .map(|n| n.rect())
        .filter(|r| r.width() > r.height())
        .collect();
    assert!(flat.is_empty(), "{when}: {flat:?}");
}

/// `crowded` in `view`, each row open in the compact one.
fn list(view: CommandView, sheet: bool) -> H {
    let (_, mut h) = window(|s| {
        crowded(s);
        s.me.command_view = view;
        // What they printed is in panels of their own.
        s.command_runs.values_mut().for_each(|r| r.lines.clear());
    });
    h.set_size(vec2(2000.0, 2600.0));
    h.run_ok();
    if sheet {
        click(&mut h, "2 remote commands");
    }
    if view == CommandView::Compact {
        let names = parts(&h).into_iter().filter(|p| p.role == Role::Button);
        for p in names {
            h.get_by_role_and_label(Role::Button, &p.said)
                .click_accesskit();
            h.run_ok();
        }
    }
    h
}

const VIEWS: [CommandView; 2] = [CommandView::Full, CommandView::Compact];

#[test]
fn every_row_is_whole_in_the_smallest_windows() {
    for view in VIEWS {
        let mut h = list(view, false);
        let whole = parts(&h);
        assert!(
            whole
                .iter()
                .any(|p| p.said == "Delete Café crème and names")
        );
        for size in SMALLEST {
            h.set_size(size);
            h.run_ok();
            let when = format!("at {size:?} in {view:?}");
            fits(&parts(&h), &whole, edge(&h), &when);
            // At 200% the buttons that transfer are wider than the list.
            if size.x > 450.0 {
                no_sideways_bar(&h, &when);
            }
        }
    }
}

#[test]
fn every_row_is_whole_at_every_width() {
    let mut h = list(CommandView::Full, false);
    let whole = parts(&h);
    for wide in (450..=1300).step_by(25) {
        h.set_size(vec2(wide as f32, 2600.0));
        h.run_ok();
        fits(&parts(&h), &whole, edge(&h), &format!("at {wide}"));
    }
}

#[test]
fn every_row_in_the_sheet_of_a_computers_commands_is_whole_too() {
    for view in VIEWS {
        let mut h = list(view, true);
        let whole = parts(&h);
        assert!(whole.iter().any(|p| p.said == "Run Tail logs in ops"));
        for size in SMALLEST {
            h.set_size(size);
            h.run_ok();
            let edge = h.get_by_label("Close").rect().right();
            fits(
                &parts(&h),
                &whole,
                edge,
                &format!("at {size:?} in {view:?}"),
            );
        }
    }
}
