//! Filled buttons: the main action of a view or dialog in the accent, a
//! destructive one in its own fill, each a step from it under the pointer
//! and pressed, over what the look draws under a filled button.

use super::super::theme::{self, Paint, Palette, decor, states};
use super::super::tips::Tips as _;
use egui::{
    Button, CornerRadius, Response, RichText, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui,
    Vec2, WidgetText,
};

/// How far inside a filled button the ring of the keyboard goes, and the
/// widest it gets there.
const INSIDE: u8 = 2;
const RING: f32 = 2.0;

/// A filled button in `paint` for the main action of a view or dialog.
pub fn filled(ui: &mut Ui, enabled: bool, text: &str, paint: Paint, tall: bool) -> Response {
    let button = Button::new(words(text, paint));
    let least = if tall { 36.0 } else { 0.0 };
    add_filled(ui, enabled, button, paint, least)
}

/// A filled button that keeps the keyboard while it is off for what it
/// started.
pub fn held(ui: &mut Ui, on: bool, text: &str, paint: Paint) -> Response {
    let radius = theme::form(ui.ctx()).radius;
    let b = Button::new(words(text, paint)).corner_radius(CornerRadius::same(radius));
    glowing(ui, paint, |ui| super::super::held::button(ui, on, b))
}

/// `filled` in `room` points: a longer text is cut short, and a tip has all
/// of it.
pub fn filled_in(ui: &mut Ui, room: f32, enabled: bool, text: &str, paint: Paint) -> Response {
    let within = room - 2.0 * ui.spacing().button_padding.x;
    let cut = Some(TextWrapMode::Truncate);
    let laid = WidgetText::from(words(text, paint)).into_galley(ui, cut, within, TextStyle::Button);
    let short = laid.elided;
    let r = add_filled(ui, enabled, Button::new(laid), paint, 0.0);
    if short { r.tip(text) } else { r }
}

fn words(text: &str, paint: Paint) -> RichText {
    RichText::new(text)
        .color(paint.text)
        .font(theme::action_font())
}

fn add_filled(ui: &mut Ui, enabled: bool, b: Button<'_>, paint: Paint, least: f32) -> Response {
    let radius = theme::form(ui.ctx()).radius;
    let b = b
        .corner_radius(CornerRadius::same(radius))
        .min_size(Vec2::new(0.0, least));
    glowing(ui, paint, |ui| ui.add_enabled(enabled, b))
}

/// Runs `add`, which adds a button filled in `paint`, over what its look
/// draws under one. A button that is off gets none of it: a glow would say
/// it is lit. The ring of the keyboard goes inside the fill: along its
/// edge, a ground of the colour of its text would swallow it, and the
/// button only look smaller.
pub fn glowing(ui: &mut Ui, paint: Paint, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let under = decor::reserve(ui);
    let form = theme::form(ui.ctx());
    let mut ring = Stroke::NONE;
    let r = with_fill(ui, paint, |ui| {
        if !form.heavy {
            ring = std::mem::take(&mut ui.visuals_mut().widgets.active.bg_stroke);
        }
        add(ui)
    });
    if r.enabled() && !super::super::held::holds(&r) {
        decor::under_button(ui, under, &r);
    }
    if r.has_focus() && ring.width > 0.0 {
        ring.width = ring.width.min(RING);
        let radius = CornerRadius::same(form.radius.saturating_sub(INSIDE));
        let at = r.rect.shrink(f32::from(INSIDE));
        ui.painter()
            .rect_stroke(at, radius, ring, StrokeKind::Inside);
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
