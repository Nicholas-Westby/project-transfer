//! Where the keyboard is, shown on controls that have no frame of their
//! own: links, icon buttons, the More button and list headers. Framed
//! buttons draw the same ring themselves.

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
    let radius = CornerRadius::same(super::theme::form(ui.ctx()).radius);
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
    let button = &r.header_response;
    // The header makes its id inside its own Ui. Use that actual id for
    // both the request and the state, then let egui draw the change.
    if button.enabled()
        && let Some(open) = super::said::expansion(ui.ctx(), button.id)
        && let Some(mut state) = egui::collapsing_header::CollapsingState::load(ui.ctx(), button.id)
        && state.is_open() != open
    {
        state.toggle(ui);
        state.store(ui.ctx());
    }
    ring(ui, button, button.rect);
    r
}
