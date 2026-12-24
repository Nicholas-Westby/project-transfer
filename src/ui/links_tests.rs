use super::*;
use egui::{Event, RawInput, Rect, Shape};

/// The rect `add` gives its widget, and the smallest box drawn with a fill
/// you can see under the pointer once it rests on that widget. A frameless
/// button draws a clear one of its own.
fn under_pointer(add: impl Fn(&mut Ui) -> Rect) -> (Rect, Option<Rect>) {
    let ctx = egui::Context::default();
    crate::ui::theme::install(&ctx);
    let at = std::cell::Cell::new(Rect::NOTHING);
    let frame = |input: RawInput| {
        let mut out = ctx.run_ui(input, |ui| at.set(add(ui)));
        // Nothing is drawn; its font textures are not needed.
        out.textures_delta.clear();
        out.shapes
    };
    frame(RawInput::default());
    let at = at.get();
    let pointer = RawInput {
        events: vec![Event::PointerMoved(at.center())],
        ..Default::default()
    };
    let under = frame(pointer)
        .into_iter()
        .filter_map(|c| match c.shape {
            Shape::Rect(r) if r.fill.a() > 0 && r.rect.contains(at.center()) => Some(r.rect),
            _ => None,
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()));
    (at, under)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// As high as the button beside it, and no wider than what is at the end of
/// a row has room for.
#[test]
fn a_links_backdrop_is_as_high_as_a_button_and_close_to_its_text() {
    let (framed, _) = under_pointer(|ui| ui.button("Edit").rect);
    let (link, under) = under_pointer(|ui| quiet(ui, "Edit", None).rect);
    let backdrop = under.expect("a backdrop under the pointer");
    assert!(
        near(backdrop.width(), link.width() + 2.0 * REACH),
        "{backdrop:?} {link:?}"
    );
    assert!(
        near(backdrop.height(), framed.height()),
        "{backdrop:?} {framed:?}"
    );
    assert!(near(backdrop.center().x, link.center().x));
    assert!(near(backdrop.center().y, link.center().y));
}

#[test]
fn an_icons_backdrop_is_about_square() {
    let (icon, under) = under_pointer(|ui| icon_button(ui, "⚙", "Settings").rect);
    let backdrop = under.expect("a backdrop under the pointer");
    // A button's box would be wide and flat around one symbol.
    let off = backdrop.width() - backdrop.height();
    assert!(off.abs() <= 1.5, "{backdrop:?} {icon:?}");
    assert!(backdrop.contains_rect(icon), "{backdrop:?} {icon:?}");
}

/// Two of them side by side, both lit: one under the pointer and one with
/// the keyboard.
#[test]
fn the_backdrops_of_two_links_side_by_side_leave_room_between_them() {
    let gap = std::cell::Cell::new(0.0);
    under_pointer(|ui| {
        gap.set(gap_of(ui));
        ui.label("").rect
    });
    assert!(gap.get() >= 2.0 * REACH + 2.0, "{}", gap.get());
}

fn gap_of(ui: &Ui) -> f32 {
    gap(ui)
}

/// A gap that reached past the edge would widen all that comes after it.
#[test]
fn the_gap_before_a_link_that_wraps_ends_with_the_line() {
    let ctx = egui::Context::default();
    crate::ui::theme::install(&ctx);
    // The words, the link and all of the row, in room `width` wide.
    let row = |width: f32| {
        let mut at = None;
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            ui.set_max_width(width);
            let row = ui.horizontal_wrapped(|ui| {
                let words = ui.label("Words").rect;
                room(ui);
                (words, quiet(ui, "Edit", None).rect)
            });
            at = Some((row.inner.0, row.inner.1, ui.min_rect()));
        });
        out.textures_delta.clear();
        at.unwrap()
    };
    let (words, link, all) = row(500.0);
    assert!(
        near(link.left() - words.right(), 16.0),
        "{words:?} {link:?}"
    );
    for width in words.width().ceil() as i32..all.width().ceil() as i32 {
        let (words, link, all) = row(width as f32);
        assert!(link.top() > words.bottom(), "{width}: {words:?} {link:?}");
        assert!(all.width() <= width as f32 + 0.5, "{width}: {all:?}");
    }
}
