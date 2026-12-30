//! What a control asks the look to draw round it: under a filled button,
//! round the shown project's row and a section heading, a sheet's title
//! noted for its backdrop, and a card's hint in the theme picker.

use super::super::{Look, Palette, look, visuals};
use super::{
    anime, blueprint, bubbles, cartoon, chalk, denim, legal, nature, neon, phosphor, title_id,
    whiteboard,
};
use egui::layers::ShapeIdx;
use egui::{Painter, Rect, Shape, Ui};

/// Keeps a place under what is drawn next, for `under_button`,
/// `shown_row` or `heading`, where the look draws there.
pub fn reserve(ui: &Ui) -> Option<ShapeIdx> {
    look(ui.ctx())
        .draws()
        .then(|| ui.painter().add(Shape::Noop))
}

/// What goes under something and what goes round it, on top.
pub(super) type Around = (Vec<Shape>, Vec<Shape>);

/// Puts `under` in the place kept, and draws `over` on top: under what is
/// there and round it, never across it.
pub(super) fn put(painter: &Painter, at: ShapeIdx, (under, over): Around) {
    painter.set(at, Shape::Vec(under));
    if !over.is_empty() {
        painter.add(Shape::Vec(over));
    }
}

/// Round a filled button, with the shadow in the place kept before it.
pub fn under_button(ui: &Ui, at: Option<ShapeIdx>, button: &egui::Response) {
    let Some(at) = at else {
        return;
    };
    let look = look(ui.ctx());
    let radius = visuals::form(look).radius;
    let rect = button.rect;
    let mut around = match look {
        Look::FutureNeon => (neon::under_button(rect, radius), Vec::new()),
        Look::GreenScreen => (
            phosphor::under_button(rect, radius, Palette::look(look)),
            Vec::new(),
        ),
        Look::Chalkboard => (Vec::new(), chalk::round_button(ui.ctx(), rect)),
        _ => Around::default(),
    };
    if matches!(look, Look::Bubbles | Look::Denim | Look::FutureNeon)
        && !button.has_focus()
        && !button.is_pointer_button_down_on()
    {
        let (shadow, rim) = super::bevel::raised(ui.ctx(), look, rect, radius);
        around.0.push(shadow);
        around.1.push(rim);
    }
    put(ui.painter(), at, around);
}

/// Round the shown project's row at `rect`, under it in the place kept
/// before it.
pub fn shown_row(ui: &Ui, at: Option<ShapeIdx>, rect: Rect) {
    let Some(at) = at else {
        return;
    };
    let look = look(ui.ctx());
    let radius = visuals::form(look).radius;
    let ctx = ui.ctx();
    let around = match look {
        Look::FutureNeon => neon::shown_row(rect, radius),
        Look::Blueprint => (Vec::new(), blueprint::shown_row(ctx, rect)),
        Look::Chalkboard => (Vec::new(), chalk::shown_row(ctx, rect)),
        Look::Cartoon => (
            Vec::new(),
            cartoon::shown_row(ctx, rect, radius, Palette::look(look)),
        ),
        Look::Anime => (Vec::new(), anime::shown_row(ctx, rect, Palette::look(look))),
        Look::Denim => (Vec::new(), denim::shown_row(ui.painter(), rect)),
        Look::Nature => (Vec::new(), nature::shown_row(ctx, rect)),
        _ => Around::default(),
    };
    put(ui.painter(), at, around);
}

/// Round a section heading whose text is at `rect`, under it in the place
/// kept before it.
pub fn heading(ui: &Ui, at: Option<ShapeIdx>, rect: Rect) {
    let Some(at) = at else {
        return;
    };
    let look = look(ui.ctx());
    let ctx = ui.ctx();
    let around = match look {
        Look::LegalPad => (Vec::new(), legal::heading(ctx, rect, Palette::look(look))),
        Look::Chalkboard => (Vec::new(), chalk::heading(ctx, rect)),
        Look::Cartoon => (cartoon::heading(ui, rect, Palette::look(look)), Vec::new()),
        Look::Anime => (anime::heading(ui, rect, Palette::look(look)), Vec::new()),
        Look::Denim => (Vec::new(), denim::heading(ui.painter(), rect)),
        Look::Nature => (Vec::new(), nature::heading(ctx, rect)),
        _ => Around::default(),
    };
    put(ui.painter(), at, around);
}

/// `heading` for one that folds what is under it: its mark is at `mark`,
/// its title at `title`, and while it is `folded` how much it holds comes
/// after that, `past_title` further on. Nothing is drawn across either.
pub fn fold_heading(ui: &Ui, at: Option<ShapeIdx>, mark: Rect, title: Rect, folded: bool) {
    let look = look(ui.ctx());
    match (look, at) {
        (Look::Cartoon, Some(at)) => {
            let plate = cartoon::fold_heading(ui, mark, title, Palette::look(look));
            put(ui.painter(), at, (plate, Vec::new()));
        }
        (Look::Anime, _) if folded => {}
        _ => heading(ui, at, title),
    }
}

/// How far what follows the title of a folded heading stands from it.
pub fn past_title(ui: &Ui) -> f32 {
    match look(ui.ctx()) {
        Look::Cartoon => 18.0,
        _ => 10.0,
    }
}

/// Notes that the title of the sheet being drawn is at `rect`, for the
/// sheet's backdrop to draw round once the sheet's size is known.
pub fn title(ui: &Ui, rect: Rect) {
    if look(ui.ctx()).draws() {
        let id = title_id(ui.layer_id());
        ui.ctx().data_mut(|d| d.insert_temp(id, rect));
    }
}

/// A hint of `look`'s drawing on its card in the theme picker.
pub fn card(painter: &Painter, rect: Rect, look: Look) {
    let painter = &painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    match look {
        Look::Dark | Look::Light | Look::HighContrast => {}
        Look::FutureNeon => neon::card(painter, rect),
        Look::LegalPad => legal::card(painter, rect),
        Look::Blueprint => blueprint::card(painter, rect),
        Look::GreenScreen => phosphor::card(painter, rect),
        Look::Chalkboard => chalk::card(painter, rect),
        Look::Cartoon => cartoon::card(painter, rect, Palette::look(look)),
        Look::Whiteboard => whiteboard::card(painter, rect),
        Look::Anime => anime::card(painter, rect),
        Look::Denim => denim::card(painter, rect),
        Look::Nature => nature::card(painter, rect, Palette::look(look)),
        Look::Bubbles => bubbles::card(painter, rect),
    }
}
