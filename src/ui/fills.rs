//! Filled buttons: the main action of a view or dialog in the accent, a
//! destructive one in its own fill, each a step from it under the pointer
//! and pressed, over what the look draws under a filled button.

use super::super::theme::{self, Paint, Palette, decor, states};
use egui::{Button, CornerRadius, Response, RichText, Stroke, Ui, Vec2};

/// A filled button in `paint` for the main action of a view or dialog.
pub fn filled(ui: &mut Ui, enabled: bool, text: &str, paint: Paint, tall: bool) -> Response {
    let radius = theme::form(ui.ctx()).radius;
    let mut b = Button::new(
        RichText::new(text)
            .color(paint.text)
            .font(theme::action_font()),
    )
    .corner_radius(CornerRadius::same(radius));
    if tall {
        b = b.min_size(Vec2::new(0.0, 36.0));
    }
    glowing(ui, |ui| {
        with_fill(ui, paint, |ui| ui.add_enabled(enabled, b))
    })
}

/// Runs `add`, which adds a filled button, over what its look draws
/// under one. A button that is off gets none of it: a glow would say it
/// is lit.
pub fn glowing(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let under = decor::reserve(ui);
    let r = add(ui);
    if r.enabled() {
        decor::under_button(ui, under, &r);
    }
    r
}

/// Runs `add` with buttons filled in `paint`, a step from it under the
/// pointer and another while pressed, each a fill of its own with the
/// text still at 4.5:1 (`theme::states::of`). A clear fill takes the
/// list's own. A fill set on a button itself stays the same in every
/// state, so it never showed a hover. A look with heavy outlines outlines
/// a filled button as it does every other control, as wide in every
/// state, so it never moves.
pub fn with_fill<R>(ui: &mut Ui, paint: Paint, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    let [width, _, ring] = theme::visuals::widths(&form, ui.ctx().pixels_per_point());
    let rest = paint.fill;
    let heavy = form.heavy && rest.a() != 0;
    let outline = if heavy {
        Stroke::new(width, pal.outline)
    } else {
        Stroke::NONE
    };
    let ([hover, press], edge) = if rest.a() == 0 {
        ([pal.clear_hover, pal.clear_press], pal.ink)
    } else {
        (states::of(paint), paint.text)
    };
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        // A disabled button draws with these too, faded.
        for (state, fill) in [
            (&mut w.noninteractive, rest),
            (&mut w.inactive, rest),
            (&mut w.hovered, hover),
            (&mut w.active, press),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = outline;
        }
        // Keyboard focus shares the pressed look; keep it visible, in the
        // colour of the text, which stands out from the fill by design.
        // A heavy look rings it outside instead (`decor::finish`).
        if !heavy {
            w.active.bg_stroke = Stroke::new(ring, edge);
        }
        add(ui)
    })
    .inner
}

pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let paint = Palette::of(ui.ctx()).primary;
    filled(ui, true, text, paint, false)
}

pub fn danger(ui: &mut Ui, text: &str) -> Response {
    let paint = Palette::of(ui.ctx()).danger;
    filled(ui, true, text, paint, false)
}
