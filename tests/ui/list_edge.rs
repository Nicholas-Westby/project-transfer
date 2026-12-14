//! The edge of a resizable project list under the pointer: dragged, kept
//! between the smallest list and the room the project needs, double-clicked
//! to fit the names, and still while a sheet is open. The keyboard and
//! screen readers are in list_edge_keys.rs.

use crate::ui_support::SIZE;
use crate::ui_support::list::{
    EDGE, at, drag, edge, let_go, list_width, named, request, saved, with,
};
use egui::accesskit::{Action as A11y, Role};
use egui::{CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::model::ListWidth;
use project_transfer::ui::Sheet;

const TIP: &str = "Drag to change the width of the list. Double-click to fit the names.";
/// SIZE's width less the 600 points the project keeps.
const WIDEST: f32 = 500.0;
/// Too long for a medium list.
const LONG: &str = "a-name-too-long-for-a-medium-list";

#[test]
fn only_a_resizable_list_has_an_edge() {
    for width in [ListWidth::Small, ListWidth::Medium, ListWidth::FitContent] {
        let h = at(with(width), SIZE);
        assert!(h.query_by_role_and_label(Role::Splitter, EDGE).is_none());
    }
}

#[test]
fn the_edge_follows_the_pointer_and_is_saved_once_let_go() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let grab = edge(&h).rect().center();
    assert_eq!(grab.x, 300.0);
    drag(&mut h, grab, grab + vec2(30.0, 0.0));
    assert_eq!(list_width(&h), 330.0);
    h.hover_at(grab + vec2(52.4, 80.0));
    h.run();
    assert_eq!(list_width(&h), 352.0);
    assert!(saved(&fake).is_empty(), "saved while dragging");
    let_go(&mut h, grab + vec2(52.4, 80.0));
    // In whole points.
    assert_eq!(saved(&fake), [ListWidth::Resizable(352.0)]);
    // Shown while it is saved.
    assert_eq!(list_width(&h), 352.0);
}

#[test]
fn the_tip_shows_on_hover_but_not_while_dragging() {
    let mut h = at(with(ListWidth::Resizable(300.0)), SIZE);
    let grab = edge(&h).rect().center();
    h.hover_at(grab);
    h.run();
    assert!(h.query_by_label(TIP).is_some(), "no tip on hover");
    // The edge stays under the pointer, where egui keeps an open tip open.
    drag(&mut h, grab, grab + vec2(40.0, 0.0));
    assert!(h.query_by_label(TIP).is_none(), "the tip follows the drag");
}

#[test]
fn the_edge_keeps_hold_where_it_was_taken() {
    let mut h = at(with(ListWidth::Resizable(300.0)), SIZE);
    // Just left of the edge: the list must not jump to the pointer.
    drag(&mut h, Pos2::new(297.0, 300.0), Pos2::new(327.0, 300.0));
    assert_eq!(list_width(&h), 330.0);
}

#[test]
fn the_edge_stops_where_the_list_or_the_project_would_be_too_small() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let grab = edge(&h).rect().center();
    drag(&mut h, grab, Pos2::new(40.0, grab.y));
    assert_eq!(list_width(&h), 230.0);
    h.hover_at(Pos2::new(1000.0, grab.y));
    h.run();
    assert_eq!(list_width(&h), WIDEST);
    let_go(&mut h, Pos2::new(1000.0, grab.y));
    assert_eq!(saved(&fake), [ListWidth::Resizable(WIDEST)]);
}

#[test]
fn escape_puts_a_dragged_edge_back() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let grab = edge(&h).rect().center();
    drag(&mut h, grab, grab + vec2(40.0, 0.0));
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(list_width(&h), 300.0);
    // The rest of that drag changes nothing.
    h.hover_at(grab + vec2(90.0, 0.0));
    h.run();
    assert_eq!(list_width(&h), 300.0);
    let_go(&mut h, grab + vec2(90.0, 0.0));
    assert!(saved(&fake).is_empty());
    // The next drag works again.
    drag(&mut h, grab, grab + vec2(20.0, 0.0));
    assert_eq!(list_width(&h), 320.0);
}

#[test]
fn an_edge_let_go_where_it_was_taken_saves_nothing() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let grab = edge(&h).rect().center();
    // A click.
    h.drag_at(grab);
    h.run();
    let_go(&mut h, grab);
    // A drag that comes back.
    drag(&mut h, grab, grab + vec2(30.0, 0.0));
    h.hover_at(grab);
    h.run();
    let_go(&mut h, grab);
    assert_eq!(list_width(&h), 300.0);
    assert!(saved(&fake).is_empty());
}

#[test]
fn a_sheet_opening_mid_drag_puts_the_edge_back() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), [1600.0, 900.0]);
    let grab = edge(&h).rect().center();
    drag(&mut h, grab, grab + vec2(40.0, 0.0));
    assert_eq!(list_width(&h), 340.0);
    // As a computer asking to pair would.
    h.state_mut().view.sheet = Sheet::Computers;
    h.run();
    h.hover_at(grab + vec2(80.0, 0.0));
    h.run();
    let_go(&mut h, grab + vec2(80.0, 0.0));
    h.state_mut().view.sheet = Sheet::None;
    // egui keeps the sheet's hold for a frame after it closes.
    h.run_steps(3);
    assert_eq!(list_width(&h), 300.0);
    assert!(saved(&fake).is_empty());
}

#[test]
fn a_double_click_fits_the_names() {
    let long = |width| named(width, LONG);
    let fit = list_width(&at(long(ListWidth::FitContent), SIZE));
    assert!(fit > 300.0 && fit < WIDEST, "{fit}");
    let fake = long(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let pos = edge(&h).rect().center();
    // In one frame: the harness gives each queued event a frame of its
    // own, a quarter second apart, too slow for a double-click.
    for pressed in [true, false, true, false] {
        let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        });
    }
    h.run();
    assert_eq!(saved(&fake), [ListWidth::Resizable(fit)]);
    assert_eq!(list_width(&h), fit);
}

#[test]
fn only_the_main_button_drags_the_edge() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let grab = edge(&h).rect().center();
    let to = grab + vec2(40.0, 0.0);
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        let modifiers = Modifiers::NONE;
        let press = |pressed, pos| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        h.hover_at(grab);
        h.event(press(true, grab));
        h.hover_at(to);
        h.run();
        assert_eq!(list_width(&h), 300.0, "{button:?}");
        h.event(press(false, to));
        h.run();
    }
    assert!(saved(&fake).is_empty());
}

#[test]
fn the_pointer_shows_which_ways_the_edge_can_go() {
    let cursor = |width: f32, size: [f32; 2]| {
        let mut h = at(with(ListWidth::Resizable(width)), size);
        let on = edge(&h).rect().center();
        h.hover_at(on);
        h.run();
        h.output().platform_output.cursor_icon
    };
    assert_eq!(cursor(300.0, SIZE), CursorIcon::ResizeHorizontal);
    assert_eq!(cursor(230.0, SIZE), CursorIcon::ResizeEast);
    assert_eq!(cursor(WIDEST, SIZE), CursorIcon::ResizeWest);
    // A window too narrow to give the list more than its least.
    assert_eq!(cursor(230.0, [800.0, 600.0]), CursorIcon::NotAllowed);
    // Off the edge, over the list's empty part, the pointer is plain.
    let mut h = at(with(ListWidth::Resizable(300.0)), SIZE);
    h.hover_at(Pos2::new(150.0, 650.0));
    h.run();
    assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::Default);
}

#[test]
fn the_edge_holds_still_under_a_sheet() {
    // Wide, so the sheet leaves the edge uncovered.
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), [1600.0, 900.0]);
    let grab = edge(&h).rect().center();
    h.get_by_label("New project").focus();
    h.run();
    h.key_press(Key::Tab);
    h.run();
    h.state_mut().view.sheet = Sheet::Computers;
    h.run();
    drag(&mut h, grab, grab + vec2(60.0, 0.0));
    let_go(&mut h, grab + vec2(60.0, 0.0));
    h.key_press(Key::ArrowRight);
    h.run();
    let more = request(&h, A11y::Increment, None);
    h.event(more);
    h.run();
    assert_eq!(list_width(&h), 300.0);
    assert!(saved(&fake).is_empty());
}

#[test]
fn a_width_too_wide_for_the_window_moves_from_where_it_shows() {
    let fake = with(ListWidth::Resizable(480.0));
    let mut h = at(fake.clone(), crate::ui_support::SMALLEST);
    assert_eq!(edge(&h).accesskit_node().numeric_value(), Some(300.0));
    let grab = edge(&h).rect().center();
    drag(&mut h, grab, grab - vec2(20.0, 0.0));
    let_go(&mut h, grab - vec2(20.0, 0.0));
    assert_eq!(saved(&fake), [ListWidth::Resizable(280.0)]);
}
