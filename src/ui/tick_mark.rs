//! The box of a row that can be ticked: a project in the list, a line of a
//! preview. One drawing, so both read as the same control. And checkboxes,
//! which a look that fills a ticked box fills the same way.

use super::theme::{self, Palette, decor, states};
use super::{focus, links, widgets};
use egui::{
    Color32, CornerRadius, Frame, Margin, Rect, Response, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetText,
};

/// A checkbox named `text`. A look with heavy outlines fills the box while
/// it is ticked, as the list's ticked rows are, the check in the colour
/// that stands on that fill.
#[allow(clippy::disallowed_methods)] // what the ban points to
pub fn checkbox(ui: &mut Ui, checked: &mut bool, text: impl Into<WidgetText>) -> Response {
    let text = text.into();
    let on = *checked;
    let r = filled_if(ui, on, |ui| ui.checkbox(checked, text));
    note(ui, &r);
    r
}

/// A radio button named `text`.
pub fn radio(ui: &mut Ui, on: bool, text: impl Into<WidgetText>) -> Response {
    let r = ui.radio(on, text.into());
    note(ui, &r);
    r
}

/// A checkbox named `text` with what it means under it, as one item.
pub fn explained(
    ui: &mut Ui,
    checked: &mut bool,
    text: impl Into<WidgetText>,
    note: impl Into<String>,
) -> Response {
    grouped(ui, |ui| {
        let r = checkbox(ui, checked, text);
        choice_note(ui, note);
        r
    })
}

/// Draws `add` with hardly a gap between its lines, so they read as one item.
pub fn grouped<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        add(ui)
    })
    .inner
}

/// Small print under a checkbox or radio button, lined up with its text.
pub fn choice_note(ui: &mut Ui, text: impl Into<String>) {
    under(ui, |ui| widgets::small_muted(ui, text));
}

/// Draws `add` under a checkbox or radio button, lined up with its text.
pub fn under<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let left = ui.spacing().icon_width + ui.spacing().icon_spacing;
    let margin = Margin {
        left: left as i8,
        ..Margin::ZERO
    };
    Frame::new().inner_margin(margin).show(ui, add).inner
}

/// Notes the box round the checkbox or radio button `r` and its words, where
/// a heavy look rings it. Other looks light up its small box alone.
pub fn note(ui: &Ui, r: &Response) {
    let at = r.rect.expand2(Vec2::new(links::REACH, 0.0));
    focus::note_as(ui, r.id, at, focus::Ring::Heavy);
}

/// Runs `add`, which adds a checkbox that is `ticked` or not, with its box
/// filled as `checkbox` fills it. The ids of what `add` makes stay the
/// same either way, so the keyboard stays on a box it ticks.
pub fn filled_if<R>(ui: &mut Ui, ticked: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !ticked || !theme::form(ui.ctx()).heavy {
        return add(ui);
    }
    let tick = Palette::of(ui.ctx()).tick;
    let [hover, press] = states::of(tick);
    let kept = ui.visuals().widgets.clone();
    let w = &mut ui.visuals_mut().widgets;
    for (state, fill) in [
        (&mut w.noninteractive, tick.fill),
        (&mut w.inactive, tick.fill),
        (&mut w.hovered, hover),
        (&mut w.active, press),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke.color = tick.text;
    }
    let out = add(ui);
    ui.visuals_mut().widgets = kept;
    out
}

/// Draws the box `side` points across, centred in `rect`: filled with
/// `fill` and a check mark while ticked, an outline in `edge` while not.
/// A look with heavy outlines rings a ticked box in its ink too, as it
/// does every control: its fill can be as light as the row under it.
pub(super) fn draw(ui: &Ui, rect: Rect, side: f32, ticked: bool, fill: Color32, edge: Color32) {
    let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let p = ui.painter();
    let corner = CornerRadius::same(3);
    if !ticked {
        p.rect_stroke(r, corner, Stroke::new(1.2, edge), StrokeKind::Inside);
        return;
    }
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    // The edge goes in the fill's own shape: a long list has a box a row.
    let inked = if form.heavy {
        let width = decor::pixels::whole(form.outline, ui.ctx().pixels_per_point());
        Stroke::new(width, pal.outline)
    } else {
        Stroke::NONE
    };
    p.rect(r, corner, fill, inked, StrokeKind::Inside);
    // Drawn for a 14-point box and scaled to this one.
    let at = |x: f32, y: f32| r.min + Vec2::new(x, y) * (side / 14.0);
    let mark = vec![at(3.5, 7.3), at(6.0, 9.8), at(10.6, 4.4)];
    p.add(Shape::line(mark, Stroke::new(1.8, pal.on(fill))));
}

#[cfg(test)]
#[path = "tick_mark_tests.rs"]
mod tests;
