//! Where the keyboard is, shown on controls that have no frame of their
//! own: links, icon buttons, the More button and list headers. Framed
//! buttons draw the same ring themselves.

use egui::{
    CollapsingHeader, CollapsingResponse, CornerRadius, EventFilter, Key, Rect, Response, Stroke,
    Ui, UiBuilder,
};
use std::fmt::Debug;
use std::hash::Hash;

/// Draws `add` with ids that go by `name`, which is its own among all that
/// `ui` draws. egui counts what was drawn before into the ids it makes,
/// `push_id`'s too, so a line that came or went above a control would take
/// the keyboard off it.
pub fn keep<R>(ui: &mut Ui, name: impl Hash + Debug, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with(name);
    ui.scope_builder(UiBuilder::new().scope_id(id), add).inner
}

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

/// Leaves the keys that `keep` names to `r` while it has the keyboard.
/// Else an arrow takes the keyboard to the control next in its direction,
/// which can be the button that starts a transfer.
pub fn hold(ui: &Ui, r: &Response, keep: EventFilter) {
    if !r.has_focus() {
        return;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, keep));
    if r.gained_focus() {
        // egui holds them from the frame after the keyboard came: have that
        // frame now, before the next key.
        ui.ctx().request_repaint();
    }
}

/// Keeps the arrows from taking the keyboard to `r`. Tab still does, and
/// so does a screen reader.
pub fn not_by_arrow(ui: &Ui, r: &Response) {
    let arrows = [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ];
    if !r.has_focus() && ui.input(|i| arrows.iter().any(|a| i.key_pressed(*a))) {
        // Only in this frame, as a screen reader could not reach it either.
        ui.memory_mut(|m| m.ignore_focus(r.id));
    }
}

/// Right opens the list under `header` and Left shuts it, as in a file
/// manager. Neither goes on to what stands beside it.
fn by_arrow(ui: &Ui, header: &Response) -> Option<bool> {
    let sideways = EventFilter {
        horizontal_arrows: true,
        ..Default::default()
    };
    hold(ui, header, sideways);
    if !header.has_focus() || header.gained_focus() {
        return None;
    }
    let pressed = |key| ui.input(|i| i.modifiers.is_none() && i.key_pressed(key));
    let opens = pressed(Key::ArrowRight);
    (opens || pressed(Key::ArrowLeft)).then_some(opens)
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
    let asked = super::said::expansion(ui.ctx(), button.id).or_else(|| by_arrow(ui, button));
    if button.enabled()
        && let Some(open) = asked
        && let Some(mut state) = egui::collapsing_header::CollapsingState::load(ui.ctx(), button.id)
        && state.is_open() != open
    {
        state.toggle(ui);
        state.store(ui.ctx());
    }
    ring(ui, button, button.rect);
    r
}
