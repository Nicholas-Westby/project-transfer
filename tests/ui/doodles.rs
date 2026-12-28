//! Easter eggs have no controls of their own and send no actions.

use crate::ui_support::{
    FakeBackend,
    list::{drag, let_go},
    ui_harness,
};
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;

fn marks(h: &Harness<'static, App>, at: Pos2) -> bool {
    let room = Rect::from_center_size(at, vec2(150., 90.));
    fn here(s: &Shape, room: Rect) -> bool {
        match s {
            Shape::Vec(shapes) => shapes.iter().any(|s| here(s, room)),
            Shape::Mesh(mesh) => {
                !mesh.vertices.is_empty() && room.contains_rect(mesh.calc_bounds())
            }
            _ => false,
        }
    }
    h.output().shapes.iter().any(|c| here(&c.shape, room))
}

#[test]
fn bare_board_takes_a_stroke_and_right_click_erases_it() {
    use ThemeChoice::*;
    for theme in [Chalkboard, Whiteboard, Bubbles, Dark] {
        let fake = FakeBackend::seeded();
        fake.update(|s| s.me.theme = theme);
        let mut h = ui_harness(fake.clone());
        // Beside the line about the folder without a place, which ends
        // well before it.
        let bare = h
            .get_by_label_contains("has no folder on")
            .rect()
            .center()
            .y;
        for mid in [pos2(115., 560.), pos2(955., bare)] {
            assert!(!marks(&h, mid));
            let to = mid + vec2(50., 10.);
            drag(&mut h, mid - vec2(50., 10.), to);
            let_go(&mut h, to);
            assert_eq!(marks(&h, mid), theme != Dark, "{theme:?} at {mid:?}");
            for pressed in [true, false] {
                h.input_mut().events.push(Event::PointerButton {
                    pos: mid,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            h.run_ok();
            assert!(!marks(&h, mid));
        }
        assert!(fake.actions().is_empty());
    }
}

#[test]
fn dragging_off_a_button_or_over_a_modal_leaves_no_chalk() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.theme = ThemeChoice::Chalkboard);
    let mut h = ui_harness(fake.clone());
    let at = h.get_by_label("New project").rect().center();
    let to = at + vec2(42., 29.);
    drag(&mut h, at, to);
    let_go(&mut h, to);
    assert!(!marks(&h, at));
    h.get_by_label("Add command").click();
    h.run_ok();
    let mid = pos2(115., 560.);
    drag(&mut h, mid, mid + vec2(30., 0.));
    assert!(!marks(&h, mid));
    assert!(fake.actions().is_empty());
}
