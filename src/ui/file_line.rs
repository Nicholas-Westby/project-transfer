//! One line of a copy in the viewer. Lines never wrap. Each has its number,
//! a sign where it differs from the other copy, and a line under what
//! differs in it, so none of that rests on colour.

use super::theme::Palette;
use crate::viewer::rows::{Row, apart};
use crate::viewer::text::{Text, columns, expand_tabs};
use egui::text::CCursor;
use egui::{
    Align, Align2, Color32, FontId, Galley, Label, Layout, Rangef, Rect, RichText, Role, Sense, Ui,
    UiBuilder, WidgetInfo, vec2,
};
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

/// The height of one line.
pub const ROW: f32 = 18.0;
/// Characters of a line drawn at most; a longer line ends in "…".
const LONGEST: usize = 2_000;
const FONT: f32 = 13.0;
/// Room left of each line.
const PAD: f32 = 6.0;
/// The line under what differs in a line, and the one where it lacks what
/// the other copy has.
const THIN: f32 = 2.0;

/// What a line is beside the other copy.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    Same,
    /// The other copy has this line otherwise.
    Changed,
    /// Only this copy has it.
    Only,
}

impl Mark {
    pub(super) fn of(row: Row, other_has: bool) -> Mark {
        match (row.differs, other_has) {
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
        }
    }
}

/// One line to draw: its number from 1, what it is, and its text, of which
/// `part` differs from the line it faces (`parts`).
pub(super) struct Line<'a> {
    pub number: usize,
    pub mark: Mark,
    pub text: &'a str,
    pub part: Option<Range<usize>>,
}

/// The gutter before the lines: the widest number, a space and the sign.
pub(super) struct Gutter {
    pub width: f32,
    glyph: f32,
}

impl Gutter {
    pub(super) fn for_lines(ui: &Ui, lines: usize) -> Gutter {
        let glyph = glyph_width(ui);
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

/// How wide a pane's content is for lines `columns` wide.
pub(super) fn content_width(ui: &Ui, columns: usize) -> f32 {
    columns.min(LONGEST + 1) as f32 * glyph_width(ui) + 2.0 * PAD
}

fn glyph_width(ui: &Ui) -> f32 {
    let font = FontId::monospace(FONT);
    ui.ctx().fonts_mut(|f| f.glyph_width(&font, '0'))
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
    let number = line.number;
    match line.mark {
        Mark::Same => format!("Line {number}: {shown}"),
        Mark::Changed => format!("Line {number}, changed: {shown}"),
        Mark::Only => format!("Line {number}, only {whose}: {shown}"),
    }
}

pub(super) fn draw_line(
    ui: &mut Ui,
    line: Option<Line<'_>>,
    whose: &str,
    gutter: &Gutter,
    width: f32,
    fill: Option<Color32>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let Some(line) = line else {
        return;
    };
    let pal = Palette::of(ui.ctx());
    let font = FontId::monospace(FONT);
    // The number and the sign are painted: the line's words say both. They
    // stay where they are while the text scrolls sideways under them.
    let shows = ui.clip_rect();
    let left = rect.with_min_x(rect.left().max(shows.left())).left_center();
    let number_end = left + vec2(gutter.width - 2.0 * gutter.glyph - PAD, 0.0);
    let p = ui.painter();
    p.text(
        number_end,
        Align2::RIGHT_CENTER,
        line.number.to_string(),
        font.clone(),
        pal.muted(),
    );
    let sign_at = left + vec2(gutter.width - 1.5 * gutter.glyph - PAD / 2.0, 0.0);
    p.text(
        sign_at,
        Align2::CENTER_CENTER,
        line.mark.sign(),
        font.clone(),
        pal.ink,
    );
    let shown = shown_line(line.text);
    let inner = UiBuilder::new()
        .max_rect(rect.with_min_x(rect.left() + gutter.width))
        .layout(Layout::left_to_right(Align::Center));
    let said = said(&line, whose, &shown);
    ui.scope_builder(inner, |ui| {
        ui.set_clip_rect(shows.with_min_x(left.x + gutter.width - PAD / 2.0));
        if let Some(part) = &line.part {
            let galley = laid_out(ui, shown.to_string());
            draw_part(ui, &pal, &galley, part, ui.max_rect());
        }
        let text = RichText::new(shown.as_ref()).font(font).color(pal.ink);
        ui.add(Label::new(text).extend())
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    });
}

/// `text` as a line shows it, for where its characters are.
fn laid_out(ui: &Ui, text: String) -> Arc<Galley> {
    let font = FontId::monospace(FONT);
    ui.painter()
        .layout_no_wrap(text, font, Color32::PLACEHOLDER)
}

/// Draws what differs in a line, `part` of its text, behind it: tinted more
/// than the rest, with a line under it, so that it takes no eye for the
/// tint. `rect` is where the text goes.
fn draw_part(ui: &Ui, pal: &Palette, text: &Galley, part: &Range<usize>, rect: Rect) {
    let x = |n: usize| rect.left() + text.pos_from_cursor(CCursor::new(n)).left();
    let across = Rangef::new(x(part.start), x(part.end));
    let p = ui.painter();
    if across.span() < THIN {
        let here = Rect::from_x_y_ranges(across.min..=across.min + THIN, rect.y_range());
        p.rect_filled(here, 0.0, pal.changed);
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

/// What two lines that face each other don't have in common, in characters
/// as they are drawn. The "…" a long line ends in stands for the rest.
pub(super) fn parts(lines: [&str; 2]) -> Option<[Range<usize>; 2]> {
    let apart = apart(lines[0], lines[1])?;
    Some([0, 1].map(|i| {
        let (line, at) = (lines[i], &apart[i]);
        let long = column(line, line.len()) > LONGEST;
        match column(line, at.start) {
            start if long && start >= LONGEST => LONGEST..LONGEST + 1,
            start => start..column(line, at.end),
        }
    }))
}

/// How many characters are drawn before `byte` of `line`, with the "…".
fn column(line: &str, byte: usize) -> usize {
    columns(head(&line[..byte])).min(LONGEST + 1)
}

/// What of `text` can matter to how it is drawn: a minified line can be a
/// megabyte.
fn head(text: &str) -> &str {
    let end = text.char_indices().nth(LONGEST + 1);
    end.map_or(text, |(i, _)| &text[..i])
}

/// `text` as drawn: tabs as spaces, cut to `LONGEST` characters.
fn shown_line(text: &str) -> Cow<'_, str> {
    cut(expand_tabs(head(text)))
}

/// `line`, cut to `LONGEST` characters for drawing.
fn cut(line: Cow<'_, str>) -> Cow<'_, str> {
    match line.char_indices().nth(LONGEST) {
        Some((i, _)) => Cow::Owned(format!("{}…", &line[..i])),
        None => line,
    }
}

#[cfg(test)]
#[path = "file_line_tests.rs"]
mod tests;
