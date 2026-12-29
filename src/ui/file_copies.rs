//! What the viewer shows of a file's copies: what is said of them, whose
//! each is, and their lines, which open at the first difference.

use super::file_header::{Side, header};
use super::file_layout::Lines;
use super::file_notes::{alike_note, endings_note, note, text_of};
use super::file_pair::Two;
use super::file_panes::{One, single};
use super::theme::Palette;
use super::{file_both, file_diffs, said, widgets};
use crate::model::Direction;
use crate::units::size;
use crate::viewer::text::{Body, Text};
use crate::viewer::{FileView, Pane, Shown};
use egui::{RichText, Ui};

/// The copies the sheet shows, and what the transfer does to them.
pub struct Copied<'a> {
    view: &'a FileView,
    shown: &'a Shown,
    direction: Direction,
    peer: &'a str,
    unticked: bool,
    /// Long lines go on in the next row.
    wrap: bool,
    /// The sentence on what differs, and whether it fits beside its
    /// buttons. If not, it goes over them with the rest of what is said.
    differs: Option<String>,
    beside: bool,
}

impl<'a> Copied<'a> {
    /// `way` is where the transfer goes, and whether the file's line is
    /// unticked. Long lines go on in the next row if they `wrap`.
    pub fn new(
        ui: &Ui,
        view: &'a FileView,
        shown: &'a Shown,
        way: (Direction, bool),
        peer: &'a str,
        wrap: bool,
    ) -> Copied<'a> {
        let all = &shown.differences;
        let differs = file_diffs::summary(shown, peer, wrap);
        Copied {
            view,
            shown,
            direction: way.0,
            peer,
            unticked: way.1,
            wrap,
            beside: file_diffs::fits(ui, &differs, all.len()),
            differs: (!all.is_empty()).then_some(differs),
        }
    }

    /// Whether any lines show, which take all the room there is.
    pub fn has_lines(&self) -> bool {
        let copies = [&self.shown.here, &self.shown.there].into_iter().flatten();
        copies.filter_map(text_of).any(|t| !t.is_empty())
    }

    /// What the transfer does to the file, what the copies differ in that
    /// their lines don't show, and whose each copy is.
    pub fn about(&self, ui: &mut Ui) {
        let (shown, peer) = (self.shown, self.peer);
        let note = note(self.view.ask.copies, self.direction, peer, self.unticked);
        let endings = endings_note(shown, peer);
        let alike = alike_note(shown, endings.is_some());
        let muted = Palette::of(ui.ctx()).muted();
        let differs = self.differs.clone().filter(|_| !self.beside);
        for line in [note, endings, alike, differs].into_iter().flatten() {
            ui.add(egui::Label::new(RichText::new(line).color(muted)).wrap());
        }
        ui.add_space(6.0);
        match (&shown.here, &shown.there) {
            (Some(here), Some(there)) => {
                // Over their copies, beside which there may be a bar.
                let lines = text_of(here).zip(text_of(there));
                let beside = lines.map_or(0.0, |_| file_both::beside(ui, self.view.opened));
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - beside);
                    ui.columns(2, |cols| {
                        self.header(&mut cols[0], Side::Here, here);
                        self.header(&mut cols[1], Side::There, there);
                    });
                });
            }
            (Some(here), None) if shown.waiting => ui.columns(2, |cols| {
                self.header(&mut cols[0], Side::Here, here);
                said::busy(&mut cols[1], format!("Reading the copy on {peer}…"));
            }),
            (Some(here), None) => self.header(ui, Side::Here, here),
            (None, Some(there)) => self.header(ui, Side::There, there),
            (None, None) => {}
        }
    }

    fn header(&self, ui: &mut Ui, side: Side, pane: &Result<Pane, String>) {
        let (view, peer) = (self.view, self.peer);
        header(ui, side, pane, view, self.direction, peer, self.unticked);
    }

    /// The copies' lines, `tall` points of them, with the buttons that go
    /// from one difference to the next.
    pub fn copies(&self, ui: &mut Ui, tall: f32) {
        let rel = &self.view.ask.rel;
        let names = [format!("{rel} here"), format!("{rel} on {}", self.peer)];
        let one = |ui: &mut Ui, pane, i: usize| self.one(ui, pane, &names[i], tall);
        match (&self.shown.here, &self.shown.there) {
            (Some(here), Some(there)) => match text_of(here).zip(text_of(there)) {
                Some((a, b)) => self.both(ui, [a, b], &names, tall),
                None => ui.columns(2, |cols| {
                    one(&mut cols[0], here, 0);
                    one(&mut cols[1], there, 1);
                }),
            },
            (Some(here), None) if self.shown.waiting => {
                ui.columns(2, |cols| one(&mut cols[0], here, 0));
            }
            (Some(here), None) => one(ui, here, 0),
            (None, Some(there)) => one(ui, there, 1),
            (None, None) => {}
        }
    }

    /// Both copies side by side, called `names`, in `tall` points with the
    /// buttons over them.
    fn both(&self, ui: &mut Ui, texts: [&Text; 2], names: &[String; 2], tall: f32) {
        let there = format!("on {}", self.peer);
        let two = Two {
            lines: Lines {
                texts,
                rows: &self.shown.rows,
                within: &self.shown.within,
                differences: &self.shown.differences,
            },
            names: [&names[0], &names[1]],
            whose: ["here", &there],
            opened: self.view.opened,
            wrap: self.wrap,
        };
        let differs = self.differs.as_deref().filter(|_| self.beside);
        file_both::show(ui, &two, differs, tall);
    }

    /// The lines of one copy, called `name`, or what stands in for them.
    fn one(&self, ui: &mut Ui, pane: &Result<Pane, String>, name: &str, tall: f32) {
        let text = match pane {
            Err(why) => {
                widgets::error_text(ui, why);
                return;
            }
            Ok(Pane {
                body: Body::Binary,
                size: n,
                ..
            }) => {
                let n = size(*n);
                let why = format!("This copy isn't text, so it can't be shown. It is {n}.");
                let muted = Palette::of(ui.ctx()).muted();
                ui.add(egui::Label::new(RichText::new(why).color(muted)).wrap());
                return;
            }
            Ok(Pane {
                body: Body::Text(text),
                ..
            }) => text,
        };
        if text.is_empty() {
            widgets::muted(ui, "This copy is empty.");
            return;
        }
        let one = One {
            text,
            name,
            opened: self.view.opened,
            wrap: self.wrap,
        };
        single(ui, &one, tall);
    }
}

#[cfg(test)]
#[path = "file_copies_tests.rs"]
mod tests;
