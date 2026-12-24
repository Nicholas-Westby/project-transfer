//! Settings' theme picker: a card per theme, drawn in that theme's own
//! colours, that a screen reader hears as a radio button in a group
//! called Theme. Tab reaches each card and the arrow keys move between
//! them, stopping at the grid's edges (`arrows`); Space or Enter chooses.
//! The chosen card has a check and an accent outline, not only colours.

use super::focus;
use super::theme::decor::pixels;
use super::theme::{Look, Palette, decor, form, semibold};
use crate::model::ThemeChoice;
use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Painter, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Theme, Ui, WidgetInfo, pos2, vec2,
};

/// The narrowest a card gets before the row loses a column.
const NARROWEST: f32 = 100.0;
const TALL: f32 = 64.0;
/// Between cells.
const GAP: f32 = 10.0;
/// Round a card inside its cell: room for the chosen card's outline, 2.5
/// to 4.5 points out, and clear of it, the focus ring the cell's edge
/// takes, 3 points at most, so focus shows on the chosen card too.
const PAD: f32 = 9.0;
/// Under a card, for its name.
const NAME: f32 = 24.0;
const MOST_COLUMNS: f32 = 5.0;

/// Shows a card for every theme, `now` chosen. Returns the theme chosen
/// this frame, if another.
pub fn show(ui: &mut Ui, now: ThemeChoice) -> Option<ThemeChoice> {
    let mut picked = None;
    let drawn = ui.scope(|ui| {
        let width = ui.available_width();
        let room = (width + GAP) / (NARROWEST + 2.0 * PAD + GAP);
        let columns = room.floor().clamp(1.0, MOST_COLUMNS) as usize;
        let cell = (width - GAP * (columns - 1) as f32) / columns as f32;
        super::arrows::group(ui, |ui| {
            // In whichever row the width puts it, a card keeps the keyboard.
            let ids = ui.scope_id();
            for row in ThemeChoice::ALL.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for &choice in row {
                        let name = choice.name();
                        let add = |ui: &mut Ui| card(ui, choice, name, choice == now, cell);
                        let r = focus::keep_as(ui, ids.with(name), add);
                        if r.clicked() && choice != now {
                            picked = Some(choice);
                        }
                    }
                });
            }
        });
    });
    let named = || WidgetInfo::labeled(Role::RadioGroup, true, "Theme");
    drawn.response.widget_info(named);
    picked
}

/// One theme's card, `width` wide, with its name under it.
fn card(ui: &mut Ui, choice: ThemeChoice, name: &str, chosen: bool, width: f32) -> Response {
    let size = vec2(width, PAD + TALL + NAME + PAD);
    let (cell, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if !ui.is_rect_visible(cell) {
        return r;
    }
    let pal = Palette::of(ui.ctx());
    let f = form(ui.ctx());
    let card = Rect::from_min_size(cell.min + vec2(PAD, PAD), vec2(width - 2.0 * PAD, TALL));
    let painter = ui.painter();
    let radius = CornerRadius::same(8);
    match choice {
        // Both of what it may show, side by side.
        ThemeChoice::System => {
            let (left, right) = card.split_left_right_at_fraction(0.5);
            preview(&painter.with_clip_rect(left), card, Look::Dark);
            preview(&painter.with_clip_rect(right), card, Look::Light);
        }
        _ => preview(painter, card, Look::of(choice, Theme::Dark)),
    }
    // Its edge stands out from the sheet whatever the card's own colours.
    let edge = if r.hovered() { pal.route } else { pal.outline };
    let ppp = ui.ctx().pixels_per_point();
    let line = |pt: f32| pixels::whole(pt, ppp);
    painter.rect_stroke(
        card,
        radius,
        Stroke::new(line(1.0), edge),
        StrokeKind::Outside,
    );
    if chosen {
        let outline = Stroke::new(line(f.outline.max(2.0)), pal.route);
        painter.rect_stroke(card.expand(2.5), radius, outline, StrokeKind::Outside);
        check(painter, card, &pal, line(2.0));
    }
    let text = if chosen { pal.ink } else { pal.muted() };
    let font = FontId::new(14.0, semibold());
    let at = pos2(card.center().x, card.bottom() + NAME / 2.0 + 1.0);
    painter.text(at, Align2::CENTER_CENTER, name, font, text);
    focus::ring(ui, &r, cell);
    r
}

/// What a theme looks like, in a card at `card`: its ground, a surface
/// with "Aa" in its ink, and its accent and three status colours.
fn preview(painter: &Painter, card: Rect, look: Look) {
    let p = Palette::look(look);
    painter.rect_filled(card, CornerRadius::same(8), p.ground);
    decor::card(painter, card, look);
    let chip = Rect::from_min_size(card.min + vec2(9.0, 9.0), vec2(39.0, 28.0));
    painter.rect_filled(chip, CornerRadius::same(5), p.surface);
    // A surface the same as the ground still shows as one.
    let edge = Stroke::new(pixels::whole(1.0, painter.pixels_per_point()), p.outline);
    painter.rect_stroke(chip, CornerRadius::same(5), edge, StrokeKind::Inside);
    let font = FontId::new(17.0, semibold());
    painter.text(chip.center(), Align2::CENTER_CENTER, "Aa", font, p.ink);
    for (i, c) in [p.route, p.added, p.changed, p.removed]
        .into_iter()
        .enumerate()
    {
        let at = pos2(card.left() + 9.0 + 14.0 * i as f32, card.bottom() - 17.0);
        let swatch = Rect::from_min_size(at, vec2(11.0, 8.0));
        painter.rect_filled(swatch, 2, c);
    }
}

/// The chosen card's check: in the accent, in a ring of the sheet's own
/// colour that keeps it apart from the card's colours under it.
fn check(painter: &Painter, card: Rect, pal: &Palette, line: f32) {
    let at = pos2(card.right() - 13.0, card.top() + 13.0);
    painter.circle(at, 9.0, pal.route, Stroke::new(line, pal.surface));
    let mark = [
        at + vec2(-4.5, 0.0),
        at + vec2(-1.5, 3.5),
        at + vec2(4.5, -3.5),
    ];
    let stroke = Stroke::new(line, pal.on(pal.route));
    painter.add(Shape::line(mark.to_vec(), stroke));
}
