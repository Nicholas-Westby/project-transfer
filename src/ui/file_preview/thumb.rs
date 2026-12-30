//! The small picture of a file in its card: itself where it is a picture or
//! a video, a page with its lines for a text, one with a sign for a picture
//! or a video that doesn't show, and a blank one for the rest. It has its
//! room before the file is read, so nothing moves once it is.

use super::super::pictures;
use super::super::theme::{self, Palette};
use super::{Card, Known};
use crate::pictures::Sort;
use crate::run_files::Look;
use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

pub const SIZE: Vec2 = vec2(72.0, 54.0);
/// The page drawn for what is no picture.
const PAGE: Vec2 = vec2(30.0, 38.0);
/// Its folded corner.
const FOLD: f32 = 8.0;

/// Draws it. Whether it was clicked, which only one that `opens` can be.
pub fn show(ui: &mut Ui, card: &Card, opens: bool) -> bool {
    // Not in the order of the Tab key: the button beside it is.
    let sense = if opens { Sense::CLICK } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(SIZE, sense);
    ui.add_space(4.0);
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let pal = Palette::of(ui.ctx());
    let radius = theme::form(ui.ctx()).radius;
    let p = ui.painter();
    p.rect_filled(rect, radius, pal.field);
    let preview = match &card.known {
        Known::Here(preview) => Some(&preview.look),
        Known::Soon | Known::Nothing => None,
    };
    match preview {
        Some(Look::Picture(picture)) => pictures::small(ui, picture, rect),
        Some(Look::Text(e)) => {
            let at = page(p, rect, &pal);
            lines(p, at, &e.text, pal.muted());
        }
        Some(Look::Nothing(what)) => {
            let at = page(p, rect, &pal);
            match what.kind.map(|k| k.sort) {
                Some(Sort::Video) => {
                    let mark = Rect::from_center_size(at.center(), vec2(9.0, 11.0));
                    pictures::play_mark(p, mark, pal.muted());
                }
                Some(Sort::Picture | Sort::Foreign) => hills(p, at, pal.muted()),
                _ => {}
            }
        }
        _ => _ = page(p, rect, &pal),
    }
    if opens {
        return r.on_hover_cursor(CursorIcon::PointingHand).clicked();
    }
    false
}

/// A sheet of paper with a folded corner, in the middle of `rect`.
fn page(p: &Painter, rect: Rect, pal: &Palette) -> Rect {
    let at = Rect::from_center_size(rect.center().round(), PAGE);
    let fold = |x: f32, y: f32| -> Pos2 { pos2(at.right() - x, at.top() + y) };
    let edge = vec![
        at.left_top(),
        fold(FOLD, 0.0),
        fold(0.0, FOLD),
        at.right_bottom(),
        at.left_bottom(),
    ];
    let line = Stroke::new(1.0, pal.outline);
    p.add(Shape::convex_polygon(edge, pal.surface, line));
    let corner = vec![fold(FOLD, 0.0), fold(FOLD, FOLD), fold(0.0, FOLD)];
    p.add(Shape::line(corner, line));
    at
}

/// Hills under a sun on the page `at`, for a picture that doesn't show.
fn hills(p: &Painter, at: Rect, ink: Color32) {
    let foot = at.bottom() - 9.0;
    for (x, high) in [(at.left() + 11.0, 9.0), (at.right() - 10.0, 6.0)] {
        let sides = [pos2(x + high, foot), pos2(x - high, foot)];
        let hill = vec![pos2(x, foot - high), sides[0], sides[1]];
        p.add(Shape::convex_polygon(hill, ink, Stroke::NONE));
    }
    let sun = pos2(at.right() - 10.0, foot - 13.0);
    p.circle_filled(sun, 2.5, ink);
}

/// The first lines of `text` that say something, as strokes on the page
/// `at`, each as long as the line is, so that a list looks other than a
/// letter.
fn lines(p: &Painter, at: Rect, text: &str, ink: Color32) {
    const APART: f32 = 5.0;
    /// So many characters go all the way across.
    const ACROSS: f32 = 48.0;
    let (left, wide) = (at.left() + 5.0, at.width() - 10.0);
    let first = at.top() + FOLD + 4.0;
    let said = text.lines().map(str::trim_end).filter(|l| !l.is_empty());
    for (n, line) in said.take(5).enumerate() {
        let long = line.chars().take(ACROSS as usize).count() as f32;
        let y = first + n as f32 * APART;
        let to = left + (wide * long / ACROSS).max(3.0);
        p.line_segment([pos2(left, y), pos2(to, y)], Stroke::new(1.5, ink));
    }
}
