//! Where two copies differ, seen along the whole file: a strip beside the
//! bar that scrolls them, as tall as what shows of the lines, with a mark
//! for each difference and a frame round the part in view. A press on it
//! goes there, and one on a mark to that very difference: in a long file a
//! point of the strip stands for more lines than show at once.
//!
//! A mark fills the half of the strip on the side of the copy that has the
//! lines, or all of it where both have them otherwise, so that the kinds
//! differ in more than colour. The sentence on what differs and the buttons
//! beside it say and do the same without a pointer.

use super::file_diffs::showing;
use super::file_panes::ROW;
use super::theme::{self, Palette};
use crate::viewer::rows::Row;
use egui::accesskit::Action;
use egui::{CornerRadius, CursorIcon, Rangef, Rect, Role, Sense, Stroke, StrokeKind, Ui};
use egui::{WidgetInfo, pos2, vec2};
use std::ops::Range;

const NAME: &str = "Where the copies differ";
const TIP: &str = "Where the copies differ. Click or drag to go there.";

/// How wide the strip is, and the room before it.
const WIDE: f32 = 14.0;
const GAP: f32 = 4.0;
/// The strip's edge, which the frame's lines have to themselves: they would
/// hide a mark.
const EDGE: f32 = 2.0;
/// What the strip takes beside the copies.
pub const BESIDE: f32 = WIDE + GAP;
/// The least a mark is tall: a line of a long file would be a hair.
const LEAST: f32 = 3.0;
/// The least the frame round the part in view is tall.
const LEAST_FRAME: f32 = 8.0;
/// Marks closer than this read as one.
const APART: f32 = 1.0;
/// How near a press has to be to a difference to go to it.
const NEAR: f32 = 5.0;
/// How far the pointer moves before a press is a drag.
const STILL: f32 = 3.0;

/// The strip for two copies whose `rows` differ in `runs`.
#[derive(Clone, Copy)]
pub struct Strip<'a> {
    pub rows: &'a [Row],
    pub runs: &'a [Range<usize>],
    /// Where it goes: `within`.
    pub at: Rect,
}

/// Where the strip goes in `room`, which it shares with copies that show
/// `view` points of their lines: at its right.
pub fn within(room: Rect, view: f32) -> Rect {
    Rect::from_min_size(pos2(room.right() - WIDE, room.top()), vec2(WIDE, view))
}

/// A mark on the strip, for one difference or a few close ones.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    /// From where to where, from the strip's top.
    at: Rangef,
    /// Whether the copy on the left, and the one on the right, has lines
    /// of it.
    has: [bool; 2],
}

/// The marks for `runs` of `rows` on a strip `tall` points tall.
fn marks(rows: &[Row], runs: &[Range<usize>], tall: f32) -> Vec<Mark> {
    let scale = tall / rows.len().max(1) as f32;
    let mut out: Vec<Mark> = Vec::new();
    for run in runs {
        let long = (run.len() as f32 * scale).max(LEAST);
        let top = (run.start as f32 * scale).min(tall - long).max(0.0);
        let at = Rangef::new(top, top + long);
        let lines = &rows[run.clone()];
        let has = [
            lines.iter().any(|r| r.left.is_some()),
            lines.iter().any(|r| r.right.is_some()),
        ];
        match out.last_mut() {
            Some(last) if at.min < last.at.max + APART => {
                last.at.max = last.at.max.max(at.max);
                last.has = [last.has[0] || has[0], last.has[1] || has[1]];
            }
            _ => out.push(Mark { at, has }),
        }
    }
    out
}

/// Where a press `y` points down a strip scrolls the copies to, whose `rows`
/// rows differ in `runs`: to the difference it is on, or else, and in a
/// drag, to have that place in the middle of the `view` points that show.
/// The strip is `tall` points tall.
fn to(runs: &[Range<usize>], rows: usize, view: f32, tall: f32, y: f32, dragged: bool) -> f32 {
    let scale = tall / rows.max(1) as f32;
    let away = |run: &Range<usize>| {
        let at = Rangef::new(run.start as f32 * scale, run.end as f32 * scale);
        (at.min - y).max(y - at.max).max(0.0)
    };
    let nearest = runs.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
    let end = (rows as f32 * ROW - view).max(0.0);
    match nearest.filter(|run| !dragged && away(run) <= NEAR) {
        Some(run) => showing(run.start).min(end),
        None => (y / scale * ROW - view / 2.0).clamp(0.0, end),
    }
}

/// From where to where the frame goes on a strip `tall` points tall, for
/// `view` points of `rows` rows that are scrolled down to `offset`.
fn frame(rows: usize, view: f32, tall: f32, offset: f32) -> Rangef {
    let lines = rows as f32 * ROW;
    let long = (view / lines * tall).max(LEAST_FRAME).min(tall);
    // Round the middle of its part: longer than that, it would else leave
    // out marks that are in view.
    let middle = (offset + view / 2.0) / lines * tall;
    let top = (middle - long / 2.0).clamp(0.0, tall - long);
    Rangef::new(top, top + long)
}

impl Strip<'_> {
    /// Where a press on the strip, or the wheel over it, scrolls copies to
    /// that are scrolled down to `offset`. Asked before they are drawn, they
    /// follow the pointer at once.
    pub fn moved(&self, ui: &Ui, offset: f32) -> Option<f32> {
        let id = ui.scope_id().with(NAME);
        // No stop for the keyboard, as the bar beside it is none.
        let r = ui.interact(self.at, id, Sense::CLICK | Sense::DRAG);
        r.widget_info(|| WidgetInfo::labeled(Role::Image, true, NAME));
        // A screen reader has no place on it to press.
        let node = |n: &mut egui::accesskit::Node| n.remove_action(Action::Click);
        ui.ctx().accesskit_node_builder(id, node);
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        let down = r.is_pointer_button_down_on();
        let pos = r.interact_pointer_pos();
        let from = ui.input(|i| i.pointer.press_origin());
        let moved = pos.zip(from).is_some_and(|(p, f)| p.distance(f) > STILL);
        // Once it is a drag it stays one, also back where it started.
        let dragged = ui.data_mut(|d| {
            let was = d.get_temp_mut_or_default::<bool>(id);
            *was = down && (*was || moved);
            *was
        });
        // Let go of within the frame it went down in, it was never down.
        if !down && !r.clicked() {
            let over = r.hovered();
            // At the pointer: under the strip is far from it.
            r.on_hover_text_at_pointer(TIP);
            let by = ui.input(|i| i.smooth_scroll_delta().y);
            let end = self.rows.len() as f32 * ROW - self.at.height();
            return (over && by != 0.0).then(|| (offset - by).clamp(0.0, end.max(0.0)));
        }
        let (inside, view) = (self.at.shrink(EDGE), self.at.height());
        let (rows, y) = (self.rows.len(), pos?.y - inside.top());
        Some(to(self.runs, rows, view, inside.height(), y, dragged))
    }

    /// Draws the strip for copies scrolled down to `offset`.
    pub fn draw(&self, ui: &Ui, offset: f32) {
        let inside = self.at.shrink(EDGE);
        let (tall, middle) = (inside.height(), inside.center().x);
        let down = |r: Rangef| inside.top() + r.min..=inside.top() + r.max;
        let pal = Palette::of(ui.ctx());
        let round = CornerRadius::same(theme::form(ui.ctx()).radius.min(3));
        // As a bar's track is.
        ui.painter().rect_filled(self.at, round, pal.ground);
        for mark in marks(self.rows, self.runs, tall) {
            let across = match mark.has {
                [true, false] => Rangef::new(inside.left(), middle - 1.0),
                [false, true] => Rangef::new(middle + 1.0, inside.right()),
                _ => inside.x_range(),
            };
            let mark = Rect::from_x_y_ranges(across, down(mark.at));
            ui.painter().rect_filled(mark, 0.0, pal.changed);
        }
        let part = frame(self.rows.len(), self.at.height(), tall, offset);
        let frame = Rect::from_x_y_ranges(inside.x_range(), down(part)).expand(EDGE);
        // A line of the ground inside it, or it would be lost on a long mark.
        for (rect, line) in [(frame, pal.outline), (frame.shrink(1.0), pal.ground)] {
            let edge = Stroke::new(1.0, line);
            ui.painter()
                .rect_stroke(rect, round, edge, StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
#[path = "file_strip_tests.rs"]
mod tests;
