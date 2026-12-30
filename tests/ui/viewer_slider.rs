//! The line between two pictures that lie over each other: by its keys, by
//! the pointer and by a screen reader.

use super::viewer_pictures::{H, LINE, button, choose, line, press, viewing};
use crate::ui_support::SIZE;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::viewer::rect;
use egui::accesskit::{Action, ActionData, ActionRequest, Role};
use egui::{Event, Key};
use egui_kittest::kittest::{NodeT, Queryable};

/// Takes the keyboard to the line from the last way before it.
pub fn tab_to_line(h: &mut H) {
    h.get_by_label("Difference").focus();
    h.run_ok();
    press(h, Key::Tab);
    assert_eq!(focused_name(h), LINE);
}

#[test]
fn the_line_goes_by_the_keys_of_a_slider() {
    let (_, mut h) = viewing(SIZE);
    choose(&mut h, "Slider");
    assert_eq!(line(&h).0, 50.0);
    tab_to_line(&mut h);
    let keys = [
        (Key::ArrowRight, 52.0),
        (Key::ArrowUp, 54.0),
        (Key::ArrowLeft, 52.0),
        (Key::ArrowDown, 50.0),
        (Key::PageUp, 60.0),
        (Key::PageDown, 50.0),
        (Key::Home, 0.0),
        (Key::ArrowLeft, 0.0),
        (Key::End, 100.0),
        (Key::ArrowRight, 100.0),
    ];
    for (key, at) in keys {
        press(&mut h, key);
        assert_eq!(line(&h).0, at, "{key:?}");
    }
    assert_eq!(line(&h).1, "All of the copy here");
    press(&mut h, Key::Home);
    assert_eq!(line(&h).1, "All of the copy on Desktop Swift Heron");
    press(&mut h, Key::PageUp);
    let said = "10% of the copy here, then the one on Desktop Swift Heron";
    assert_eq!(line(&h).1, said);
}

#[test]
fn the_line_goes_where_it_is_clicked_or_dragged() {
    let (_, mut h) = viewing(SIZE);
    choose(&mut h, "Slider");
    let all = rect(&h, LINE);
    // The picture is in the middle of what takes the pointer.
    let high = all.height() - 16.0;
    let wide = high * 1.6;
    let at = |part: f32| {
        let left = all.center().x - wide / 2.0;
        egui::pos2(left + wide * part, all.center().y)
    };
    button(&mut h, at(0.25), true);
    button(&mut h, at(0.25), false);
    assert!((line(&h).0 - 25.0).abs() < 0.5, "{:?}", line(&h));
    button(&mut h, at(0.25), true);
    h.event(Event::PointerMoved(at(0.7)));
    h.run_ok();
    assert!((line(&h).0 - 70.0).abs() < 0.5, "{:?}", line(&h));
    // Past the edge it stops there.
    h.event(Event::PointerMoved(at(1.3)));
    h.run_ok();
    assert_eq!(line(&h).0, 100.0);
    button(&mut h, at(1.3), false);
    // The keys go on from there.
    press(&mut h, Key::ArrowLeft);
    assert_eq!(line(&h).0, 98.0);
}

#[test]
fn a_screen_reader_moves_the_line() {
    let (_, mut h) = viewing(SIZE);
    choose(&mut h, "Slider");
    for (action, data, at) in [
        (Action::Increment, None, 52.0),
        (Action::Decrement, None, 50.0),
        (Action::SetValue, Some(ActionData::NumericValue(12.5)), 12.5),
        (
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
            12.5,
        ),
        (
            Action::SetValue,
            Some(ActionData::NumericValue(900.0)),
            100.0,
        ),
    ] {
        let line = h.get_by_role_and_label(Role::Slider, LINE);
        let (target_node, target_tree) = line.accesskit_node().locate();
        h.event(Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree,
            target_node,
            data,
        }));
        h.run_ok();
        assert_eq!(line_at(&h), at, "{action:?}");
    }
}

fn line_at(h: &H) -> f64 {
    line(h).0
}
