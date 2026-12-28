//! A project's row in the left column: shown, ticked or neither, with
//! its mark, and its name in full on hover when the row cuts it short.

use super::changes_words::Mark;
use super::list_width::TICK;
use super::theme::decor;
use super::theme::{Paint, Palette};
use super::tips::Tips as _;
use super::{focus, tick_mark, widgets};
use egui::{Atoms, Button, CornerRadius, RichText, Role, Sense, Ui, Vec2, WidgetInfo};

/// A project's row with a box before its name, tinted like a selected row
/// while ticked. Screen readers hear a checkbox.
pub(super) fn tick_button(
    ui: &mut Ui,
    name: &str,
    mark: Option<&Mark>,
    ticked: bool,
) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let paint = match ticked {
        true => pal.row,
        false => clear(&pal),
    };
    let color = paint.text;
    let width = ui.available_width();
    let tick = egui::IdSalt::new("tick");
    let mut atoms = Atoms::new((
        egui::Atom::custom(tick, Vec2::splat(TICK)),
        RichText::new(name).color(color),
        egui::Atom::grow(),
    ));
    if let Some(m) = mark {
        for (text, color) in &m.parts {
            atoms.push_right(RichText::new(text).small().color(*color));
        }
    }
    let radius = super::theme::form(ui.ctx()).radius;
    let laid = widgets::with_fill(ui, paint, |ui| {
        Button::new(atoms)
            .corner_radius(CornerRadius::same(radius))
            .min_size(Vec2::new(width, 30.0))
            .wrap_mode(egui::TextWrapMode::Truncate)
            .atom_ui(ui)
    });
    if let Some(rect) = laid.rect(tick) {
        tick_mark::draw(ui, rect, TICK, ticked, pal.tick.fill, pal.muted());
    }
    let r = laid.response;
    focus::note(ui, r.id, r.rect);
    let label = said(name, mark);
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, ticked, &label));
    hover_text(r, name, mark)
}

/// What a row shows on hover: its name when the row cuts it short, and
/// what its mark means.
fn hover_text(r: egui::Response, name: &str, mark: Option<&Mark>) -> egui::Response {
    // A row is as wide as the list; only a cut name asks for more.
    let cut = r
        .intrinsic_size()
        .is_some_and(|s| s.x > r.rect.width() + 0.5);
    let r = match (cut, mark) {
        (false, None) => return r,
        (false, Some(m)) => r.tip(&m.said),
        (true, None) => r.tip(name),
        (true, Some(m)) => r.tip(format!("{name}\n{}", m.said)),
    };
    // The row is named by all of that (`said`): a screen reader would say
    // it twice.
    r.ctx
        .accesskit_node_builder(r.id, |n| n.clear_description());
    r
}

/// A row's name for screen readers, with what its mark means.
fn said(name: &str, mark: Option<&Mark>) -> String {
    match mark {
        Some(m) => format!("{name}. {}", m.said),
        None => name.to_string(),
    }
}

/// A project's row: clicked to show the project, dragged to move it.
pub(super) fn project_row(
    ui: &mut Ui,
    name: &str,
    selected: bool,
    mark: Option<&Mark>,
) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let paint = if selected { pal.shown } else { clear(&pal) };
    let color = paint.text;
    let width = ui.available_width();
    // The grow atom keeps the name on the left of a wide row, and the mark
    // on the right; a long name gives way to the mark.
    let mut atoms = Atoms::new((RichText::new(name).color(color), egui::Atom::grow()));
    if let Some(m) = mark {
        for (text, color) in &m.parts {
            atoms.push_right(RichText::new(text).small().color(*color));
        }
    }
    // The look may draw under the shown row: a place for it, kept first.
    let under = selected.then(|| decor::reserve(ui)).flatten();
    let radius = super::theme::form(ui.ctx()).radius;
    let r = widgets::with_fill(ui, paint, |ui| {
        ui.add(
            Button::new(atoms)
                .corner_radius(CornerRadius::same(radius))
                .min_size(Vec2::new(width, 30.0))
                .wrap_mode(egui::TextWrapMode::Truncate)
                .sense(Sense::click_and_drag()),
        )
    });
    focus::note(ui, r.id, r.rect);
    let label = said(name, mark);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &label));
    if selected {
        super::marks::bar(ui, r.rect);
        decor::shown_row(ui, under, r.rect);
    }
    hover_text(r, name, mark)
}

/// A row that is neither shown nor ticked: no fill of its own, and its
/// name in secondary text.
fn clear(pal: &Palette) -> Paint {
    Paint {
        fill: egui::Color32::TRANSPARENT,
        text: pal.muted(),
    }
}
