//! The box of a row that can be ticked: a project in the list, a line of a
//! preview. One drawing, so both read as the same control.

use super::theme::Palette;
use egui::{Color32, CornerRadius, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};

/// Draws the box `side` points across, centred in `rect`: filled with
/// `fill` and a check mark while ticked, an outline in `edge` while not.
pub(super) fn draw(ui: &Ui, rect: Rect, side: f32, ticked: bool, fill: Color32, edge: Color32) {
    let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let p = ui.painter();
    let corner = CornerRadius::same(3);
    if !ticked {
        p.rect_stroke(r, corner, Stroke::new(1.2, edge), StrokeKind::Inside);
        return;
    }
    p.rect_filled(r, corner, fill);
    // Drawn for a 14-point box and scaled to this one.
    let at = |x: f32, y: f32| r.min + Vec2::new(x, y) * (side / 14.0);
    let mark = vec![at(3.5, 7.3), at(6.0, 9.8), at(10.6, 4.4)];
    let ink = Palette::of(ui.ctx()).on_fill();
    p.add(Shape::line(mark, Stroke::new(1.8, ink)));
}
