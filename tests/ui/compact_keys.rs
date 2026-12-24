//! The compact view of the commands by pointer and by keyboard, and the
//! controls over both lists at every width of the window.

use super::chains::{click, enter};
use super::compact::{H, at, is_open, listed, window};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::compact::{LISTED, compact, every_kind};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::CommandView;
use uuid::Uuid;

fn key(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// Presses and lets go of the pointer at `at`.
fn press(h: &mut H, at: Pos2) {
    for pressed in [true, false] {
        h.event(Event::PointerMoved(at));
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run_ok();
}

/// The second click of a double click lands where the first one did, and
/// a row's Run button must not be there by then.
#[test]
fn clicking_a_name_twice_or_more_runs_nothing() {
    let (fake, mut h) = window(compact);
    for named in &LISTED[..] {
        if named.contains("commands") || *named == "Ungrouped" {
            continue;
        }
        let on = at(&h, named).left_center() + vec2(40.0, 0.0);
        for clicks in 1..=3 {
            press(&mut h, on);
            assert_eq!(is_open(&h, named), clicks % 2 == 1, "{named}, {clicks}");
        }
        press(&mut h, on);
    }
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    assert_eq!(listed(&h), LISTED);
}

#[test]
fn the_keyboard_opens_a_name_stays_on_it_and_goes_on_into_the_row() {
    let (fake, mut h) = window(compact);
    h.get_by_label("Add command").focus();
    h.run_ok();
    for want in &LISTED[1..3] {
        key(&mut h, Key::Tab);
        assert_eq!(focused_name(&h), *want);
    }
    key(&mut h, Key::Enter);
    assert!(is_open(&h, LISTED[2]));
    assert_eq!(focused_name(&h), LISTED[2]);
    key(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Run API token");
    h.get_by_label(LISTED[2]).focus();
    h.run_ok();
    key(&mut h, Key::Space);
    assert!(!is_open(&h, LISTED[2]));
    // A row above it that grows or goes leaves the keyboard where it is.
    click(&mut h, LISTED[1]);
    h.get_by_label("Fetch dependencies").focus();
    h.run_ok();
    fake.update(|s| s.command_runs.clear());
    h.run_ok();
    assert_eq!(focused_name(&h), "Fetch dependencies");
    assert!(fake.actions().is_empty());
}

/// Collapse all goes from the row as the box is ticked, and the box must
/// not lose the keyboard to that.
#[test]
fn the_keyboard_stays_on_the_box_it_ticks() {
    let (fake, mut h) = window(every_kind);
    h.get_by_label("Collapse all command output");
    h.get_by_label("Compact").focus();
    h.run_ok();
    for view in [CommandView::Compact, CommandView::Full] {
        key(&mut h, Key::Space);
        assert_eq!(fake.actions().last(), Some(&Action::SetCommandView(view)));
        fake.update(|s| s.me.command_view = view);
        h.run_ok();
        assert_eq!(focused_name(&h), "Compact");
        let folds = h.query_by_label("Collapse all command output").is_some();
        assert_eq!(folds, view == CommandView::Full);
    }
}

/// Fails unless each of `named` is clear of the others, and all of them
/// end before `right`.
fn fit(h: &H, named: &[&str], right: f32, when: &str) {
    // The last one of a name: a sheet over the window has some of the same.
    let place = |n: &&str| {
        let last = h.get_all_by_label(n).last();
        last.unwrap_or_else(|| panic!("missing {n}")).rect()
    };
    let rects: Vec<_> = named.iter().map(|n| (*n, place(n))).collect();
    for (n, (a, ra)) in rects.iter().enumerate() {
        assert!(ra.right() <= right, "{a} {when}: {ra:?} past {right}");
        for (b, rb) in &rects[n + 1..] {
            let both = ra.intersect(*rb);
            let apart = both.width() <= 0.0 || both.height() <= 0.0;
            assert!(apart, "{a} and {b} {when}: {ra:?}, {rb:?}");
        }
    }
}

const VIEWS: [CommandView; 2] = [CommandView::Full, CommandView::Compact];

/// However narrow the window is and whatever is typed in the search.
#[test]
fn the_controls_over_the_list_fit_at_every_width() {
    for view in VIEWS {
        let (_, mut h) = window(|s| {
            every_kind(s);
            s.me.command_view = view;
        });
        enter(&mut h, "Search commands", "e");
        let mut named = vec![
            "Commands",
            "Search commands",
            "Clear search commands",
            "Compact",
            "Organize",
            "Add command",
        ];
        if view == CommandView::Full {
            named.push("Collapse all command output");
        }
        for wide in (450..=1300).step_by(20) {
            h.set_size(vec2(wide as f32, 1100.0));
            h.run_ok();
            let when = format!("at {wide} in {view:?}");
            fit(&h, &named, wide as f32 - 16.0, &when);
        }
    }
}

/// The same for the sheet of a computer's commands, which keeps its place
/// as the window is made narrower.
#[test]
fn the_controls_in_the_sheet_fit_at_every_width() {
    for view in VIEWS {
        let (_, mut h) = window(|s| {
            every_kind(s);
            s.me.command_view = view;
        });
        click(&mut h, "2 remote commands");
        enter(&mut h, "Search remote commands", "e");
        let mut named = vec![
            "Search remote commands",
            "Clear search remote commands",
            "Compact",
        ];
        if view == CommandView::Full {
            named.push("Collapse all command output");
        }
        for wide in (450..=900).step_by(15) {
            h.set_size(vec2(wide as f32, 700.0));
            h.run_ok();
            let sheet = h
                .ctx
                .memory(|m| m.area_rect(m.top_modal_layer().unwrap().id));
            let when = format!("at {wide} in {view:?}");
            fit(&h, &named, sheet.unwrap().right() - 16.0, &when);
        }
    }
}

/// Else the next Tab starts at the top of the window, once for each of the
/// commands someone clears out.
#[test]
fn a_command_deleted_by_key_leaves_the_keyboard_on_the_row_in_its_place() {
    for (view, next, last) in [
        (CommandView::Compact, "Second", "First"),
        (CommandView::Full, "Run Second", "Run First"),
    ] {
        let (fake, mut h) = window(|s| {
            s.me.command_view = view;
            let commands = &mut s.projects[0].commands;
            let model = commands[0].clone();
            *commands = ["First", "Gone", "Second"]
                .iter()
                .zip(901..)
                .map(|(label, id)| {
                    let mut c = model.clone();
                    (c.id, c.label) = (Uuid::from_u128(id), (*label).into());
                    c
                })
                .collect();
        });
        // The one in the middle, then the last one.
        for (gone, next) in [("Gone", next), ("Second", last)] {
            if view == CommandView::Compact && h.query_by_label(&format!("Delete {gone}")).is_none()
            {
                h.get_by_label(gone).focus();
                h.run_ok();
                key(&mut h, Key::Enter);
            }
            h.get_by_label(&format!("Delete {gone}")).focus();
            h.run_ok();
            key(&mut h, Key::Enter);
            h.get_by_label("Delete command").focus();
            h.run_ok();
            key(&mut h, Key::Enter);
            fake.update(|s| s.projects[0].commands.retain(|c| c.label != gone));
            h.step();
            assert_eq!(focused_name(&h), next, "{view:?}");
            // The second press of two quick ones runs nothing.
            key(&mut h, Key::Enter);
        }
        assert_eq!(fake.actions().len(), 2, "{:?}", fake.actions());
    }
}
