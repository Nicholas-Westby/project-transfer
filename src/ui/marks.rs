//! Marks that tell a state by more than colour: the chosen one of a row of
//! choices, the project shown, a line a command wrote as an error. Drawn in
//! the palette's colours as they are; their contrast is the theme's work.

use super::theme::Palette;
use egui::{Button, CornerRadius, IntoAtoms, Rect, Response, Stroke, StrokeKind, Ui, pos2, vec2};

/// How wide the bar is that marks the shown project's row, and a line of
/// error output.
pub const BAR: f32 = 3.0;

/// One of a row of choices, or of a menu's. The chosen one has a Route
/// outline besides egui's fill, which alone stands too little apart from
/// what is around it to be seen by everyone.
#[allow(clippy::disallowed_methods)]
pub fn choice<'a>(ui: &mut Ui, chosen: bool, text: impl IntoAtoms<'a>) -> Response {
    let r = ui.add(Button::selectable(chosen, text));
    if chosen {
        let route = Palette::of(ui.ctx()).route;
        let form = super::theme::form(ui.ctx());
        ui.painter().rect_stroke(
            r.rect,
            CornerRadius::same(form.radius),
            Stroke::new(form.outline.max(1.5), route),
            StrokeKind::Inside,
        );
    }
    r
}

/// A bar down the left of `rect`, inside it.
pub fn bar(ui: &Ui, rect: Rect) {
    let route = Palette::of(ui.ctx()).route;
    ui.painter()
        .rect_filled(bar_rect(rect), CornerRadius::same(1), route);
}

/// Where `bar` draws in `rect`.
pub fn bar_rect(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min + vec2(1.0, 5.0), vec2(BAR, rect.height() - 10.0))
}

/// A bar in the gutter left of the line at `rect`, for output a command
/// wrote as an error.
pub fn error_line(ui: &Ui, rect: Rect) {
    let changed = Palette::of(ui.ctx()).changed;
    let bar = Rect::from_min_max(
        pos2(rect.left() - 6.0, rect.top() + 1.0),
        pos2(rect.left() - 6.0 + BAR, rect.bottom() - 1.0),
    );
    ui.painter()
        .rect_filled(bar, CornerRadius::same(1), changed);
}
