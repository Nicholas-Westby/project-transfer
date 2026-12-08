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

#[test]
fn a_links_backdrop_is_the_box_a_button_with_its_text_has() {
    let (framed, _) = under_pointer(|ui| ui.button("Edit").rect);
    let (link, under) = under_pointer(|ui| quiet(ui, "Edit", None).rect);
    let backdrop = under.expect("a backdrop under the pointer");
    assert!(
        near(backdrop.width(), framed.width()),
        "{backdrop:?} {framed:?}"
    );
    assert!(
        near(backdrop.height(), framed.height()),
        "{backdrop:?} {framed:?}"
    );
    assert!(near(backdrop.center().x, link.center().x));
    assert!(near(backdrop.center().y, link.center().y));
}

#[test]
fn an_icons_backdrop_stays_close_around_it() {
    let (icon, under) = under_pointer(|ui| icon_button(ui, "⚙", "Settings").rect);
    let backdrop = under.expect("a backdrop under the pointer");
    // A button's box would be wide and flat around one symbol.
    assert!(
        near(backdrop.width(), icon.width() + 10.0),
        "{backdrop:?} {icon:?}"
    );
}
