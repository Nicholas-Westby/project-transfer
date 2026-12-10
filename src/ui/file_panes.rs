//! The viewer's text panes: only the rows in sight are drawn, lines never
//! wrap, and both panes scroll as one. Each line has its number, and a
//! sign where it differs from the other copy, so neither rests on colour.

use super::theme::{Palette, mix};
use crate::viewer::rows::Row;
use crate::viewer::text::{Text, expand_tabs};
use egui::{
    Align, Align2, Color32, FontId, Label, Layout, RichText, Role, ScrollArea, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo, vec2,
};
use std::borrow::Cow;

/// The height of one line.
pub const ROW: f32 = 18.0;
/// Characters of a line drawn at most; a longer line ends in "…".
const LONGEST: usize = 2_000;
const FONT: f32 = 13.0;
/// Room left of each line.
const PAD: f32 = 6.0;

/// What a line is beside the other copy.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Same,
    /// The other copy has this line otherwise.
    Changed,
    /// Only this copy has it.
    Only,
}

impl Mark {
    fn of(row: Row, other_has: bool) -> Mark {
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

/// One line to draw: its number from 1, what it is, and its text.
struct Line<'a> {
    number: usize,
    mark: Mark,
    text: &'a str,
}

/// The gutter before the lines: the widest number, a space and the sign.
struct Gutter {
    width: f32,
    glyph: f32,
}

impl Gutter {
    fn for_lines(ui: &Ui, lines: usize) -> Gutter {
        let glyph = glyph_width(ui);
        let digits = lines.max(1).to_string().len() as f32;
        Gutter {
            width: (digits + 3.0) * glyph + PAD,
            glyph,
        }
    }
}

/// Draws two copies side by side, called `names`, `height` tall, lined up
/// by `rows` and scrolled to `offset`. `whose` says whose each copy is in
/// a line's words ("here", "on Desktop Swift Heron"). Returns the offset
/// for the next frame: wherever the user moved either pane, so both
/// follow.
pub fn side_by_side(
    ui: &mut Ui,
    texts: [&Text; 2],
    rows: &[Row],
    names: [&str; 2],
    whose: [&str; 2],
    offset: Vec2,
    height: f32,
) -> Vec2 {
    let pal = Palette::of(ui.ctx());
    let gutter = Gutter::for_lines(ui, texts[0].len().max(texts[1].len()));
    // Both as wide as the wider, so they scroll the same way sideways too.
    let width = content_width(ui, texts[0].widest.max(texts[1].widest)) + gutter.width;
    let mut seen = [offset; 2];
    ui.columns(2, |cols| {
        for (i, ui) in cols.iter_mut().enumerate() {
            let text = texts[i];
            seen[i] = pane(ui, names[i], offset, height, rows.len(), width, |ui, r| {
                let row = rows[r];
                let (this, other) = if i == 0 {
                    (row.left, row.right)
                } else {
                    (row.right, row.left)
                };
                let fill = tint(&pal, row.differs, this.is_some());
                let line = this.map(|n| Line {
                    number: n + 1,
                    mark: Mark::of(row, other.is_some()),
                    text: text.line(n),
                });
                draw_line(ui, line, whose[i], &gutter, width, fill);
            });
        }
    });
    if seen[0] != offset { seen[0] } else { seen[1] }
}

/// Draws one copy's lines, called `name`, `height` tall, scrolled to
/// `offset`; returns the offset for the next frame.
pub fn single(ui: &mut Ui, text: &Text, name: &str, offset: Vec2, height: f32) -> Vec2 {
    let gutter = Gutter::for_lines(ui, text.len());
    let width = content_width(ui, text.widest) + gutter.width;
    pane(ui, name, offset, height, text.len(), width, |ui, r| {
        let line = Line {
            number: r + 1,
            mark: Mark::Same,
            text: text.line(r),
        };
        draw_line(ui, Some(line), "", &gutter, width, None);
    })
}

/// One scrolling pane, called `name`, which also tells it from the other,
/// that lays out only the rows in sight. The keys scroll it once it has the keyboard.
fn pane(
    ui: &mut Ui,
    name: &str,
    offset: Vec2,
    height: f32,
    rows: usize,
    width: f32,
    mut line: impl FnMut(&mut Ui, usize),
) -> Vec2 {
    ui.scope(|ui| {
        // Rows touch, so a run of tinted lines reads as one block.
        ui.spacing_mut().item_spacing.y = 0.0;
        let area = ScrollArea::both()
            .auto_shrink([false, false])
            .max_height(height)
            .scroll_offset(offset);
        super::scroll::text_rows(
            ui,
            ("file pane", name),
            name,
            area,
            (ROW, rows),
            |ui, range| {
                ui.set_min_width(width);
                for r in range {
                    line(ui, r);
                }
            },
        )
        .state
        .clamped_offset()
    })
    .inner
}

/// How wide a pane's content is for lines `columns` wide.
fn content_width(ui: &Ui, columns: usize) -> f32 {
    columns.min(LONGEST + 1) as f32 * glyph_width(ui) + 2.0 * PAD
}

fn glyph_width(ui: &Ui) -> f32 {
    let font = FontId::monospace(FONT);
    ui.ctx().fonts_mut(|f| f.glyph_width(&font, '0'))
}

/// A changed line, or one only this side has, in the change color; the gap
/// that faces a line only the other side has in a neutral one.
fn tint(pal: &Palette, differs: bool, has_line: bool) -> Option<Color32> {
    match (differs, has_line) {
        (false, _) => None,
        (true, true) => Some(mix(pal.surface, pal.changed, 0.22)),
        (true, false) => Some(mix(pal.surface, pal.ink, 0.06)),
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

fn draw_line(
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
    // The number and the sign are painted: the line's words say both.
    let left = rect.left_center();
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
        .max_rect(
            rect.with_min_x(rect.left() + gutter.width)
                .shrink2(vec2(0.0, 0.0)),
        )
        .layout(Layout::left_to_right(Align::Center));
    let said = said(&line, whose, &shown);
    ui.scope_builder(inner, |ui| {
        let text = RichText::new(shown.as_ref()).font(font).color(pal.ink);
        ui.add(Label::new(text).extend())
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    });
}

/// `text` as drawn: tabs as spaces, cut to `LONGEST` characters. Only its
/// start is expanded, since a minified line can be a megabyte.
fn shown_line(text: &str) -> Cow<'_, str> {
    let head = text
        .char_indices()
        .nth(LONGEST + 1)
        .map_or(text, |(i, _)| &text[..i]);
    cut(expand_tabs(head))
}

/// `line`, cut to `LONGEST` characters for drawing.
fn cut(line: Cow<'_, str>) -> Cow<'_, str> {
    match line.char_indices().nth(LONGEST) {
        Some((i, _)) => Cow::Owned(format!("{}…", &line[..i])),
        None => line,
    }
}

#[cfg(test)]
#[path = "file_panes_tests.rs"]
mod tests;
