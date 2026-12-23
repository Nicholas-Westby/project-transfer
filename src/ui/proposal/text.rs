//! Text another computer wrote, as the sheet shows it: in full and
//! wrapped, in the sheet's one scroll, never in a box of its own nor
//! scrolling sideways. What would hide in it stands out as a marker
//! (`proposals::fold`), drawn on a tag's fill in the body's slanted face,
//! unlike any text, and to a screen reader a node of its own said to be a
//! marker, which no text is. A command's lines are numbered, and a change
//! is a row for each line with its word and sign, each before the line's
//! wrapped rows, so no wrapped row reads as a line of its own. Only the
//! lines that can be seen are drawn (`rows`).

use super::super::said;
use super::super::theme::{self, Palette};
use super::rows::{Said, rows};
use crate::proposals::fold::{self, Bit, Line, Reader};
use crate::proposals::{Mark, line_marks};
use egui::cache::{ComputerMut, FrameCache};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, Frame, Label, Margin, RichText, Sense, TextStyle, Ui, pos2, vec2,
};
use std::sync::Arc;

pub type Lines = Arc<Vec<Line>>;

#[derive(Default)]
struct Folder;

impl ComputerMut<(&str, Reader), Lines> for Folder {
    fn compute(&mut self, (text, reader): (&str, Reader)) -> Lines {
        Arc::new(fold::fold(text, reader))
    }
}

#[derive(Default)]
struct Differ;

impl ComputerMut<(&str, &str), Lines> for Differ {
    fn compute(&mut self, (before, after): (&str, &str)) -> Lines {
        let marks = line_marks(before, after);
        let each = marks.iter().map(|(m, l)| (*m, l.as_str()));
        Arc::new(fold::fold_marked(each, Reader::Shell))
    }
}

/// `text`, read by `reader`, as the sheet shows it, worked out once while
/// it shows.
pub fn folded(ui: &Ui, text: &str, reader: Reader) -> Lines {
    ui.memory_mut(|m| {
        m.caches
            .cache::<FrameCache<Lines, Folder>>()
            .get((text, reader))
            .clone()
    })
}

/// The lines of a change to a command's text from `before` to `after`,
/// worked out once while it shows: a long text takes a while to compare.
pub fn diffed(ui: &Ui, before: &str, after: &str) -> Lines {
    let key = (before, after);
    ui.memory_mut(|m| {
        m.caches
            .cache::<FrameCache<Lines, Differ>>()
            .get(key)
            .clone()
    })
}

fn format(ui: &Ui, color: Color32, mono: bool) -> TextFormat {
    let style = match mono {
        true => TextStyle::Monospace,
        false => TextStyle::Body,
    };
    // In the middle of a row a marker makes taller, as the marker is.
    let valign = Align::Center;
    TextFormat {
        valign,
        ..TextFormat::simple(style.resolve(ui.style()), color)
    }
}

/// What a marker is drawn in: no text is.
pub(in crate::ui) fn marker(ui: &Ui) -> TextFormat {
    let tag = Palette::of(ui.ctx()).tag;
    let mut f = format(ui, tag.text, false);
    f.italics = true;
    f.background = tag.fill;
    f
}

/// The room on either side of a marker.
const GAP: f32 = 3.0;

/// "Line 2: an empty line", "Added: make".
fn named(lead: &str, text: &str) -> String {
    match text.is_empty() {
        true => format!("{lead}an empty line"),
        false => format!("{lead}{text}"),
    }
}

/// What a screen reader is told of `line` after `lead`, such as
/// "Line 2: ": the whole line, or with markers, each piece, the first
/// after `lead`.
fn said_of(line: &Line, lead: &str) -> Said {
    if !line.marked() {
        return vec![(named(lead, &line.text()), false)];
    }
    let each = line.bits.iter().enumerate().map(|(n, bit)| {
        let lead = if n == 0 { lead } else { "" };
        match bit {
            Bit::Text(t) => (format!("{lead}{t}"), false),
            Bit::Marker(m) => {
                let bare = m.trim_start_matches('‹').trim_end_matches('›');
                (format!("{lead}{bare}"), true)
            }
        }
    });
    each.collect()
}

/// `line` in `color`, mono for a command's text, said after `lead`: one
/// label, or with markers, a label for each piece of text and a marker
/// for each marker, flowing as one text. Where the middle of its first
/// row of text is, for what goes before it.
fn line_of(ui: &mut Ui, line: &Line, color: Color32, mono: bool, lead: &str) -> f32 {
    let text = format(ui, color, mono);
    let tall = ui.ctx().fonts_mut(|f| f.row_height(&text.font_id));
    let piece = |t: &str| LayoutJob::single_section(t.to_string(), text.clone());
    let names = said_of(line, lead);
    if !line.marked() {
        let r = ui.add(Label::new(piece(&line.text())).wrap());
        said::label(&r, &names[0].0);
        return r.rect.top() + tall / 2.0;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // A row with a marker in it is as tall as a button, and its text
        // sits in the middle of it.
        let first = ui.cursor();
        let middle = first.top() + first.height().max(tall) / 2.0;
        let mut level = None;
        for (bit, (name, _)) in line.bits.iter().zip(&names) {
            match bit {
                Bit::Text(t) => {
                    let r = ui.add(Label::new(piece(t)).wrap());
                    said::label(&r, name);
                    level.get_or_insert(middle);
                }
                Bit::Marker(m) => {
                    ui.add_space(GAP);
                    let job = LayoutJob::single_section(m.clone(), marker(ui));
                    let r = ui.add(Label::new(job).extend());
                    said::marker(ui, &r, name);
                    level.get_or_insert(r.rect.center().y);
                    ui.add_space(GAP);
                }
            }
        }
        level.unwrap_or(middle)
    })
    .inner
}

/// Behind a command's text, as behind what a command prints.
fn field(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let pal = Palette::of(ui.ctx());
    Frame::new()
        .fill(pal.field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui);
            });
        });
}

/// Each line's own row: `gutter`, painted before it in the width of
/// `columns` of the mono face, level with the line's first row, and the
/// line beside it, its wrapped rows under its first, with nothing in the
/// gutter.
fn row(ui: &mut Ui, columns: usize, gutter: &str, add: impl FnOnce(&mut Ui) -> f32) {
    let mono = TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.ctx().fonts_mut(|f| f.glyph_width(&mono, '0'));
    let muted = Palette::of(ui.ctx()).muted();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let wide = vec2(glyph * columns as f32, mono.size);
        let (rect, _) = ui.allocate_exact_size(wide, Sense::hover());
        let middle = add(ui);
        // Painted, not a label: the line's own name says it.
        let at = pos2(rect.right() - glyph, middle);
        ui.painter()
            .text(at, Align2::RIGHT_CENTER, gutter, mono, muted);
    });
}

/// What goes before a line: the words in its gutter, what a screen
/// reader hears first, and the line's colour.
struct Lead {
    gutter: String,
    said: String,
    color: Color32,
}

/// `lines` in a field's fill, each in a row of its own after its `lead`,
/// drawn while it can be seen.
fn lined(ui: &mut Ui, lines: &[Line], columns: usize, lead: impl Fn(&Line) -> Lead) {
    field(ui, |ui| {
        let draw = |ui: &mut Ui, i: usize| {
            let (line, lead) = (&lines[i], lead(&lines[i]));
            row(ui, columns, &lead.gutter, |ui| {
                line_of(ui, line, lead.color, true, &lead.said)
            });
        };
        let said = |i: usize| said_of(&lines[i], &lead(&lines[i]).said);
        rows(ui, lines.as_ptr() as usize, lines.len(), draw, said);
    });
}

/// A command's text in full, in a field's fill, each line with its
/// number before it, so a row that wraps can't pass for a line: said
/// "Line 2: …", as the file viewer says its lines.
pub fn script(ui: &mut Ui, lines: &[Line]) {
    let color = Palette::of(ui.ctx()).ink;
    let last = lines.last().map_or(1, |l| l.at);
    let columns = last.to_string().len() + 1;
    lined(ui, lines, columns, |line| Lead {
        gutter: line.at.to_string(),
        said: format!("Line {}: ", line.at),
        color,
    });
}

/// Words another computer wrote, such as a description, in the body's
/// face: lines with no marker as one text, and one with a marker in
/// pieces of its own.
pub fn words(ui: &mut Ui, lines: &[Line]) {
    let ink = Palette::of(ui.ctx()).ink;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for run in lines.chunk_by(|a, b| !a.marked() && !b.marked()) {
            match run {
                [one] if one.marked() => {
                    line_of(ui, one, ink, false, "");
                }
                plain => {
                    let text: Vec<String> = plain.iter().map(Line::text).collect();
                    let words = RichText::new(text.join("\n")).color(ink);
                    ui.add(Label::new(words).wrap());
                }
            }
        }
    });
}

/// A change to a command's text in a field's fill: each line once, a
/// removed one first and what takes its place after it, each with its
/// word and sign before it, said in words to a screen reader.
pub fn diff(ui: &mut Ui, lines: &[Line]) {
    let pal = Palette::of(ui.ctx());
    lined(ui, lines, 10, |line| {
        let (gutter, word, color) = match line.mark {
            Mark::Removed => ("Removed -", "Removed", pal.removed),
            Mark::Added => ("Added   +", "Added", pal.added),
            Mark::Same => ("", "Unchanged", pal.muted()),
        };
        let (gutter, said) = (gutter.to_string(), format!("{word}: "));
        Lead {
            gutter,
            said,
            color,
        }
    });
}

/// "2 lines", "14,999 lines".
pub fn lines_said(n: usize) -> String {
    match n {
        1 => "1 line".into(),
        n => format!("{} lines", crate::units::count(n)),
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
