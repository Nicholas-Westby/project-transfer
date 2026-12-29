//! One line of a copy in the viewer, or as much of it as goes on one row.
//! Each has its number, a sign where it differs from the other copy, and a
//! line under what differs in it, so none of that rests on colour.

use super::file_marks::shown_line;
use super::said;
use super::theme::Palette;
use crate::viewer::text::Text;
use egui::epaint::text::Glyph;
use egui::text::CCursor;
use egui::{
    Align, Align2, Color32, FontId, Galley, Label, Layout, Rangef, Rect, RichText, Role, Sense,
    Shape, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use std::ops::Range;
use std::sync::Arc;

/// The height of one row.
pub const ROW: f32 = 18.0;
const FONT: f32 = 13.0;
/// Room left of each line.
pub(super) const PAD: f32 = 6.0;
/// The line under what differs in a line, and the one where it lacks what
/// the other copy has.
const THIN: f32 = 2.0;
/// Half the foot of that last one, which a line alone is easily missed
/// without.
const FOOT: f32 = 4.0;

/// What a line is beside the other copy.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    Same,
    /// The other copy has this line otherwise.
    Changed,
    /// Only this copy has it.
    Only,
    /// Only this one has it, and the other copy came after it.
    Removed,
}

impl Mark {
    pub(super) fn of(differs: bool, other_has: bool) -> Mark {
        match (differs, other_has) {
            (false, _) => Mark::Same,
            (true, true) => Mark::Changed,
            (true, false) => Mark::Only,
        }
    }

    /// The sign in the gutter: not a colour, so it reads in any theme and
    /// to any eye.
    fn sign(self) -> &'static str {
        match self {
            Mark::Same => "",
            Mark::Changed => "~",
            Mark::Only => "+",
            Mark::Removed => "−",
        }
    }
}

/// What to draw on one row: a line, or a part of one.
pub(super) struct Line<'a> {
    /// The line's number, from 1.
    pub number: usize,
    /// It started on a row before this one, which has the number.
    pub goes_on: bool,
    pub mark: Mark,
    pub text: &'a str,
    /// What of the text differs from what it faces, in characters as they
    /// are drawn (`file_marks`).
    pub parts: Vec<Range<usize>>,
}

/// One row of a copy.
#[derive(Default)]
pub(super) struct Cell<'a> {
    pub fill: Option<Color32>,
    /// It is one of several rows of a line that differs somewhere: a rule
    /// beside the numbers holds them together.
    pub held: bool,
    /// None where the copy has nothing to face what the other one has.
    pub line: Option<Line<'a>>,
}

/// The gutter before the lines: the widest number, a space and the sign.
pub(super) struct Gutter {
    pub width: f32,
    glyph: f32,
}

impl Gutter {
    pub(super) fn for_lines(ui: &Ui, lines: usize) -> Gutter {
        let glyph = glyph_width(ui, '0');
        let digits = lines.max(1).to_string().len() as f32;
        Gutter {
            width: (digits + 3.0) * glyph + PAD,
            glyph,
        }
    }

    /// One for two copies side by side, as wide in both.
    pub(super) fn for_both(ui: &Ui, texts: [&Text; 2]) -> Gutter {
        Gutter::for_lines(ui, texts[0].len().max(texts[1].len()))
    }
}

/// What lines are written in.
pub(super) fn font() -> FontId {
    FontId::monospace(FONT)
}

/// How wide `c` is in a line.
pub(super) fn glyph_width(ui: &Ui, c: char) -> f32 {
    ui.ctx().fonts_mut(|f| f.glyph_width(&font(), c))
}

/// A changed line, or one only this side has, in the change color; the gap
/// that faces a line only the other side has in a neutral one.
pub(super) fn tint(pal: &Palette, differs: bool, has_line: bool) -> Option<Color32> {
    match (differs, has_line) {
        (false, _) => None,
        (true, true) => Some(pal.band_changed),
        (true, false) => Some(pal.gap),
    }
}

/// A line as a screen reader says it: "Line 7, changed: …".
fn said(line: &Line<'_>, whose: &str, shown: &str) -> String {
    let on = if line.goes_on { " goes on" } else { "" };
    let what = match line.mark {
        Mark::Same => String::new(),
        Mark::Changed => ", changed".to_string(),
        Mark::Only | Mark::Removed => format!(", only {whose}"),
    };
    format!("Line {}{on}{what}: {shown}", line.number)
}

/// Draws one row, `width` wide, of the copy `whose` says.
pub(super) fn draw_cell(ui: &mut Ui, cell: Cell<'_>, whose: &str, gutter: &Gutter, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let pal = Palette::of(ui.ctx());
    let shows = ui.clip_rect();
    let left = rect.with_min_x(rect.left().max(shows.left())).left_center();
    let p = ui.painter();
    if let Some(fill) = cell.fill {
        p.rect_filled(rect, 0.0, fill);
    }
    if cell.held {
        rule(ui, rect, gutter);
    }
    let Some(line) = cell.line else {
        return;
    };
    // The number and the sign are painted: the line's words say both. They
    // stay where they are while the text scrolls sideways under them.
    let number_end = left + vec2(gutter.width - 2.0 * gutter.glyph - PAD, 0.0);
    if !line.goes_on {
        p.text(
            number_end,
            Align2::RIGHT_CENTER,
            line.number.to_string(),
            font(),
            pal.muted(),
        );
    }
    let sign_at = left + vec2(gutter.width - 1.5 * gutter.glyph - PAD / 2.0, 0.0);
    p.text(
        sign_at,
        Align2::CENTER_CENTER,
        line.mark.sign(),
        font(),
        pal.ink,
    );
    let shown = shown_line(line.text);
    let inner = UiBuilder::new()
        .max_rect(rect.with_min_x(rect.left() + gutter.width))
        .layout(Layout::left_to_right(Align::Center));
    let name = said(&line, whose, &shown);
    ui.scope_builder(inner, |ui| {
        ui.set_clip_rect(shows.with_min_x(left.x + gutter.width - PAD / 2.0));
        if !line.parts.is_empty() {
            let galley = laid_out(ui, shown.to_string());
            for part in &line.parts {
                draw_part(ui, &pal, &galley, part, ui.max_rect());
            }
        }
        let text = RichText::new(shown.as_ref()).font(font()).color(pal.ink);
        let r = ui.add(Label::new(text).extend());
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
        if let Some(words) = words(&shown, &line.parts) {
            said::described(&r, &format!("Differs: {words}"));
        }
    });
}

/// Draws the rule beside the numbers on the row at `rect`: it is one of
/// several of a line that differs somewhere.
pub(super) fn rule(ui: &Ui, rect: Rect, gutter: &Gutter) {
    let left = rect.left().max(ui.clip_rect().left());
    let x = left + gutter.width - PAD;
    let down = Rect::from_x_y_ranges(x - 1.0..=x, rect.y_range());
    ui.painter()
        .rect_filled(down, 0.0, Palette::of(ui.ctx()).changed);
}

/// What the marks are on, for whoever doesn't see them.
fn words(shown: &str, parts: &[Range<usize>]) -> Option<String> {
    let part = |r: &Range<usize>| {
        shown
            .chars()
            .skip(r.start)
            .take(r.len())
            .collect::<String>()
    };
    let some = parts.iter().filter(|r| !r.is_empty()).map(part);
    let all: Vec<String> = some.collect();
    (!all.is_empty()).then(|| all.join(", "))
}

/// `text` as a line shows it, for where its characters are.
fn laid_out(ui: &Ui, text: String) -> Arc<Galley> {
    ui.painter()
        .layout_no_wrap(text, font(), Color32::PLACEHOLDER)
}

/// Where `part` of `text` is, in points from where that starts. A part with
/// nothing in it is in the blank beside its place, if there is one: on the
/// edge of a letter, the sign for it would look like a part of that.
fn across(ui: &Ui, text: &Galley, part: &Range<usize>) -> Rangef {
    let glyphs = text.rows.first().map_or(&[][..], |row| &row.glyphs);
    if glyphs.len() != text.text().chars().count() {
        // egui has some to spare in a word that is written from right to
        // left, which puts the places of all that follows out of step.
        let wide = |n: usize| {
            let before = text.text().chars().take(n).collect();
            laid_out(ui, before).size().x
        };
        return Rangef::new(wide(part.start), wide(part.end));
    }
    let x = |n: usize| text.pos_from_cursor(CCursor::new(n)).left();
    if !part.is_empty() {
        return Rangef::new(x(part.start), x(part.end));
    }
    let half = |g: Option<&Glyph>| {
        let blank = g.filter(|g| g.chr.is_whitespace());
        blank.map(|g| g.advance_width / 2.0)
    };
    let before = part.start.checked_sub(1).and_then(|n| glyphs.get(n));
    let after = glyphs.get(part.start);
    let aside = match (half(before), half(after)) {
        (Some(half), _) => -half,
        (None, Some(half)) => half,
        // Nothing else is there.
        (None, None) if after.is_none() => PAD / 2.0,
        (None, None) if before.is_none() => -THIN,
        (None, None) => 0.0,
    };
    Rangef::point(x(part.start) + aside)
}

/// Draws what differs in a line, `part` of its text, behind it: tinted more
/// than the rest, with a line under it, so that it takes no eye for the
/// tint. `rect` is where the text goes.
fn draw_part(ui: &Ui, pal: &Palette, text: &Galley, part: &Range<usize>, rect: Rect) {
    let across = across(ui, text, part);
    let across = Rangef::new(rect.left() + across.min, rect.left() + across.max);
    let p = ui.painter();
    if across.span() < THIN {
        let (middle, foot) = (across.center(), rect.bottom());
        let here = Rangef::point(middle).expand(THIN / 2.0);
        let here = Rect::from_x_y_ranges(here, rect.y_range());
        p.rect_filled(here, 0.0, pal.changed);
        let foot = vec![
            pos2(middle - FOOT, foot),
            pos2(middle, foot - FOOT - 1.0),
            pos2(middle + FOOT, foot),
        ];
        p.add(Shape::convex_polygon(foot, pal.changed, egui::Stroke::NONE));
        return;
    }
    let all = Rect::from_x_y_ranges(across, rect.y_range());
    p.rect_filled(all, 0.0, pal.part_changed);
    p.rect_filled(all.with_min_y(all.bottom() - THIN), 0.0, pal.changed);
}

/// How far into `line` its character `n` is, in points, as it is drawn.
pub(super) fn reach(ui: &Ui, line: &str, n: usize) -> f32 {
    laid_out(ui, shown_line(line).chars().take(n).collect())
        .size()
        .x
}

#[cfg(test)]
#[path = "file_line_tests.rs"]
mod tests;
