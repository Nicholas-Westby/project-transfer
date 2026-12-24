//! The edge of a resizable project list from the keyboard and screen
//! readers: Tab reaches it, the arrow keys move it and it is saved once they
//! are let go, Enter fits the names, and screen readers hear a splitter they
//! can set. The pointer is in list_edge.rs.

use crate::ui_support::SIZE;
use crate::ui_support::list::{at, edge, list_width, named, request, saved, with};
use egui::Event;
use egui::accesskit::{Action as A11y, ActionData, Orientation};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::model::ListWidth;
use project_transfer::ui::{App, Sheet};

/// SIZE's width less the 600 points the project keeps.
const WIDEST: f32 = 500.0;

/// Gives the edge the keyboard the way a person would: Tab after the list's
/// last control.
fn tab_to_edge(h: &mut Harness<'static, App>) {
    h.get_by_label("New project").focus();
    h.run();
    h.key_press(Key::Tab);
    h.run();
    assert!(
        h.get_by_label("Tour · Projects")
            .accesskit_node()
            .is_focused()
    );
    h.key_press(Key::Tab);
    h.run();
    assert!(edge(h).accesskit_node().is_focused());
}

#[test]
fn screen_readers_hear_a_splitter_with_its_width_and_limits() {
    let h = at(with(ListWidth::Resizable(300.0)), SIZE);
    let e = edge(&h);
    let node = e.accesskit_node();
    assert_eq!(node.numeric_value(), Some(300.0));
    assert_eq!(node.min_numeric_value(), Some(230.0));
    assert_eq!(node.max_numeric_value(), Some(WIDEST as f64));
    assert_eq!(node.numeric_value_step(), Some(10.0));
    assert_eq!(node.orientation(), Some(Orientation::Vertical));
    let told = node.description().unwrap_or_default();
    assert!(told.contains("Enter fits the names"), "{told}");
    for action in [
        A11y::Increment,
        A11y::Decrement,
        A11y::SetValue,
        A11y::Focus,
        A11y::Click,
    ] {
        assert!(node.data().supports_action(action), "{action:?}");
    }
}

#[test]
fn arrow_keys_move_the_edge_once_tab_reaches_it() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    // Not before the edge has the keyboard.
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(list_width(&h), 300.0);
    // After the list's last control, before the project's first.
    tab_to_edge(&mut h);
    let mut press = |m: Modifiers, key: Key| {
        h.key_press_modifiers(m, key);
        h.run();
        list_width(&h)
    };
    assert_eq!(press(Modifiers::NONE, Key::ArrowRight), 310.0);
    assert_eq!(press(Modifiers::SHIFT, Key::ArrowRight), 360.0);
    assert_eq!(press(Modifiers::NONE, Key::ArrowLeft), 350.0);
    assert_eq!(press(Modifiers::NONE, Key::Home), 230.0);
    assert_eq!(press(Modifiers::NONE, Key::End), WIDEST);
    assert!(
        edge(&h).accesskit_node().is_focused(),
        "a key took the focus"
    );
    use ListWidth::Resizable as R;
    let want = [R(310.0), R(360.0), R(350.0), R(230.0), R(WIDEST)];
    assert_eq!(saved(&fake), want);
}

#[test]
fn a_held_arrow_key_moves_the_edge_and_saves_once_let_go() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    tab_to_edge(&mut h);
    let right = |pressed, repeat| Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Modifiers::NONE,
    };
    h.event(right(true, false));
    for _ in 0..4 {
        h.event(right(true, true));
    }
    h.run();
    assert_eq!(list_width(&h), 350.0);
    assert!(saved(&fake).is_empty(), "saved while the key is down");
    h.event(right(false, false));
    h.run();
    assert_eq!(saved(&fake), [ListWidth::Resizable(350.0)]);
    assert_eq!(list_width(&h), 350.0);
    // Nothing of the hold is left over for the next step.
    let less = request(&h, A11y::Decrement, None);
    h.event(less);
    h.run();
    h.run();
    use ListWidth::Resizable as R;
    assert_eq!(saved(&fake), [R(350.0), R(340.0)]);
    assert_eq!(list_width(&h), 340.0);
}

#[test]
fn a_sheet_opening_while_a_key_is_held_puts_the_edge_back() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    tab_to_edge(&mut h);
    let right = |pressed| Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    h.event(right(true));
    h.run();
    assert_eq!(list_width(&h), 310.0);
    // As a computer asking to pair would.
    h.state_mut().view.sheet = Sheet::Computers;
    h.run();
    h.event(right(false));
    h.run();
    h.state_mut().view.sheet = Sheet::None;
    // egui keeps the sheet's hold for a frame after it closes.
    h.run_steps(3);
    assert_eq!(list_width(&h), 300.0);
    assert!(saved(&fake).is_empty());
}

#[test]
fn enter_or_a_screen_readers_click_fits_the_names() {
    let long = |width| named(width, "a-name-too-long-for-a-medium-list");
    let fit = list_width(&at(long(ListWidth::FitContent), SIZE));
    let fake = long(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    tab_to_edge(&mut h);
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(saved(&fake), [ListWidth::Resizable(fit)]);
    assert_eq!(list_width(&h), fit);
    let fake = long(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let click = request(&h, A11y::Click, None);
    h.event(click);
    h.run();
    assert_eq!(saved(&fake), [ListWidth::Resizable(fit)]);
}

#[test]
fn screen_reader_actions_move_the_edge() {
    let fake = with(ListWidth::Resizable(300.0));
    let mut h = at(fake.clone(), SIZE);
    let mut ask = |action, data| {
        let asked = request(&h, action, data);
        h.event(asked);
        h.run();
        list_width(&h)
    };
    assert_eq!(ask(A11y::Increment, None), 310.0);
    assert_eq!(ask(A11y::Decrement, None), 300.0);
    let to = |v| Some(ActionData::NumericValue(v));
    assert_eq!(ask(A11y::SetValue, to(420.0)), 420.0);
    assert_eq!(ask(A11y::SetValue, to(9000.0)), WIDEST);
    assert_eq!(ask(A11y::SetValue, to(f64::NAN)), WIDEST);
}
