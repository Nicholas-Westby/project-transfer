//! The lines of a copy in the viewer, and a pane of one copy alone
//! (`file_pair` has two). Only the rows in sight are drawn.

use super::file_layout::{Layout, Lines, Piece};
use super::file_line::{Cell, Gutter, Line, Mark, PAD, ROW, draw_cell};
use super::file_place::Top;
use super::file_room::{text_width, written};
use crate::viewer::rows::Row;
use crate::viewer::text::Text;
use egui::{Id, ScrollArea, Ui, Vec2, vec2};
use std::collections::BTreeSet;
use std::sync::Arc;

/// One copy alone.
#[derive(Clone, Copy)]
pub struct One<'a> {
    pub text: &'a Text,
    pub name: &'a str,
    /// Which opening of the viewer it is in.
    pub opened: u64,
    /// Long lines go on in the next row, instead of out of sight.
    pub wrap: bool,
}

/// Where one copy is, and in which rows that is.
#[derive(Clone, Default)]
struct At {
    opened: u64,
    offset: Vec2,
    top: Top,
    layout: Arc<Layout>,
}

fn id() -> Id {
    Id::unique("where one copy is")
}

fn at(ui: &Ui, opened: u64) -> Option<At> {
    let at: Option<At> = ui.data(|d| d.get_temp(id()));
    at.filter(|at| at.opened == opened)
}

/// What the one copy of the opening `opened` had at the top, if someone moved
/// it.
pub(super) fn top_of(ui: &Ui, opened: u64) -> Option<Top> {
    let top = at(ui, opened)?.top;
    (top != Top::default()).then_some(top)
}

/// Draws the lines of `one`, `height` tall. They stay where they are scrolled
/// to, by their text, when they are laid out anew.
pub fn single(ui: &mut Ui, one: &One<'_>, height: f32) {
    let gutter = Gutter::for_lines(ui, one.text.len());
    let (layout, wide) = one.laid_out(ui, gutter.width, height);
    let mut at = at(ui, one.opened).unwrap_or(At {
        opened: one.opened,
        ..At::default()
    });
    if !Arc::ptr_eq(&at.layout, &layout) {
        let across = if one.wrap { 0.0 } else { at.offset.x };
        at.offset = vec2(across, at.top.down(&layout));
        at.layout = layout.clone();
    }
    let rows = layout.pieces.len();
    let offset = pane(ui, one.name, at.offset, height, rows, wide, |ui, r| {
        let Piece { pair, at, .. } = &layout.pieces[r];
        let line = Line {
            number: pair + 1,
            goes_on: at[0].start > 0,
            mark: Mark::Same,
            text: &one.text.line(*pair)[at[0].clone()],
            parts: Vec::new(),
        };
        let cell = Cell {
            line: Some(line),
            ..Cell::default()
        };
        draw_cell(ui, cell, "", &gutter, wide);
    });
    // In the frame the sheet opens in, which goes unseen, nobody moved them:
    // only their room was another.
    if !ui.is_visible() {
        return;
    }
    if offset != at.offset {
        at.offset = offset;
        at.top = Top::of(&layout, offset.y);
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id(), at));
}

impl One<'_> {
    /// Its lines in the room there is, `height` tall, and how wide the widest
    /// row is with its number, which is `number` wide.
    fn laid_out(&self, ui: &Ui, number: f32, height: f32) -> (Arc<Layout>, f32) {
        let mut copy = ui.available_width();
        loop {
            let text = text_width(ui, copy - number);
            let layout = self.layout(ui, text);
            let wide = match self.wrap {
                true => number + text + PAD,
                false => number + layout.wide + 2.0 * PAD,
            };
            let bar = copy < ui.available_width();
            if bar || layout.pieces.len() as f32 * ROW <= height {
                return (layout, wide);
            }
            copy -= ui.spacing().scroll.allocated_width().max(0.1);
        }
    }

    /// Its lines in rows whose text is `wide` points wide.
    fn layout(&self, ui: &Ui, wide: f32) -> Arc<Layout> {
        let line = |n| Row {
            left: Some(n),
            right: None,
            differs: false,
        };
        // Made only when they are needed: a long file has many.
        let rows = || (0..self.text.len()).map(line).collect::<Vec<Row>>();
        fn lines<'a>(text: &'a Text, rows: &'a [Row]) -> Lines<'a> {
            Lines {
                texts: [text, text],
                rows,
                within: &[],
                differences: &[],
            }
        }
        let none = BTreeSet::new();
        match self.wrap {
            true => written(ui, self.opened, "one", wide, &none, |pen| {
                Layout::wrapped(&lines(self.text, &rows()), pen, &none)
            }),
            false => written(ui, self.opened, "one whole", 0.0, &none, |pen| {
                Layout::whole(&lines(self.text, &rows()), pen)
            }),
        }
    }
}

/// One scrolling pane, called `name`, that lays out only the rows in
/// sight. The keys scroll it once it has the keyboard.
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
        as_lines(ui);
        let area = ScrollArea::both()
            .auto_shrink([false, false])
            .max_height(height)
            // A sheet has the height it had last frame: this gives the
            // lines theirs at once.
            .min_scrolled_height(height)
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

/// Has `ui` show lines of a copy: they touch, so that a run of tinted ones
/// reads as one block, and none fades at the edge, where the numbers are.
pub(super) fn as_lines(ui: &mut Ui) {
    let s = ui.spacing_mut();
    s.item_spacing.y = 0.0;
    s.scroll.fade.strength = 0.0;
}

#[cfg(test)]
#[path = "file_panes_tests.rs"]
pub(super) mod tests;
