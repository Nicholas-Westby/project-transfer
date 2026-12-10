//! Where the keyboard is, shown on controls that have no frame of their
//! own: links, icon buttons, the More button and list headers. Framed
//! buttons draw the same ring themselves.

use super::theme::CONTROL_RADIUS;
use egui::{CollapsingHeader, CollapsingResponse, CornerRadius, Rect, Response, Stroke, Ui};

/// The ring a focused control gets: the stroke framed buttons draw.
pub fn stroke(ui: &Ui) -> Stroke {
    ui.visuals().widgets.active.bg_stroke
}

/// Draws the ring round `rect` while `r` has the keyboard.
pub fn ring(ui: &Ui, r: &Response, rect: Rect) {
    if r.has_focus() {
        around(ui, rect);
    }
}

/// Draws the ring round `rect`.
pub fn around(ui: &Ui, rect: Rect) {
    let radius = CornerRadius::same(CONTROL_RADIUS);
    ui.painter()
        .rect_stroke(rect, radius, stroke(ui), egui::StrokeKind::Inside);
}

/// Shows a list under a header that opens and shuts it. egui draws such a
/// header the same with the keyboard on it as without.
pub fn collapsing<R>(
    ui: &mut Ui,
    header: CollapsingHeader,
    body: impl FnOnce(&mut Ui) -> R,
) -> CollapsingResponse<R> {
    let r = header.show(ui, body);
    ring(ui, &r.header_response, r.header_response.rect);
    r
}
