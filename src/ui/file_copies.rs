//! What the viewer shows of a file's copies: what is said of them, whose
//! each is, and their lines, which open at the first difference.

use super::file_diffs;
use super::file_header::{Side, header};
use super::file_line::ROW;
use super::file_notes::{alike_note, endings_note, note, text_of};
use super::file_pair::{Room, Two, side_by_side};
use super::file_panes::single;
use super::file_place::Place;
use super::theme::Palette;
use super::{said, widgets};
use crate::model::Direction;
use crate::units::size;
use crate::viewer::text::{Body, Text};
use crate::viewer::{FileView, Pane, Shown};
use egui::{Id, RichText, Ui, Vec2};
use std::ops::Range;

/// The copies the sheet shows, and what the transfer does to them.
pub struct Copied<'a> {
    view: &'a FileView,
    shown: &'a Shown,
    direction: Direction,
    peer: &'a str,
    unticked: bool,
    /// The sentence on what differs, and whether it fits beside its
    /// buttons. If not, it goes over them with the rest of what is said.
    differs: Option<String>,
    beside: bool,
    /// The runs of lines where the copies differ.
    runs: Vec<Range<usize>>,
}

impl<'a> Copied<'a> {
    /// `way` is where the transfer goes, and whether the file's line is
    /// unticked.
    pub fn new(
        ui: &Ui,
        view: &'a FileView,
        shown: &'a Shown,
        way: (Direction, bool),
        peer: &'a str,
    ) -> Copied<'a> {
        let runs = file_diffs::runs(&shown.rows);
        let differs = file_diffs::sentence(&shown.rows, &runs, peer, shown.cut());
        Copied {
            view,
            shown,
            direction: way.0,
            peer,
            unticked: way.1,
            beside: file_diffs::fits(ui, &differs, runs.len()),
            differs: (!runs.is_empty()).then_some(differs),
            runs,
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
                let beside = lines.and_then(|_| last_room(ui));
                let beside = beside.map_or(0.0, |r| r.beside());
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
        // Each opening starts anew, even of a file opened before.
        let id = Id::unique(("file_view_scroll", self.view.opened));
        let kept: Option<Place> = ui.data(|d| d.get_temp(id));
        let from = kept.unwrap_or_default();
        let rel = &self.view.ask.rel;
        let names = [format!("{rel} here"), format!("{rel} on {}", self.peer)];
        let names = [names[0].as_str(), names[1].as_str()];
        let one = |ui: &mut Ui, pane, name| {
            let offset = content(ui, pane, name, from.offset, tall)?;
            (offset != from.offset).then_some(Place { offset, ..from })
        };
        let next = match (&self.shown.here, &self.shown.there) {
            (Some(here), Some(there)) => match text_of(here).zip(text_of(there)) {
                Some((a, b)) => self.both(ui, [a, b], names, kept, tall),
                None => ui.columns(2, |cols| {
                    let left = one(&mut cols[0], here, names[0]);
                    one(&mut cols[1], there, names[1]).or(left)
                }),
            },
            (Some(here), None) if self.shown.waiting => {
                ui.columns(2, |cols| one(&mut cols[0], here, names[0]))
            }
            (Some(here), None) => one(ui, here, names[0]),
            (None, Some(there)) => one(ui, there, names[1]),
            (None, None) => None,
        };
        // In the frame the sheet opens in, which goes unseen, nobody moved
        // them: only their room was another.
        if let Some(next) = next.filter(|_| ui.is_visible()) {
            ui.data_mut(|d| d.insert_temp(id, next));
            // What was drawn before the lines moved catches up.
            ui.ctx().request_repaint();
        }
    }

    /// Both copies side by side, called `names`, in `tall` points with the
    /// buttons over them. They are where they were `kept`, or at the first
    /// difference until someone moves them. Returns where that was.
    fn both(
        &self,
        ui: &mut Ui,
        texts: [&Text; 2],
        names: [&str; 2],
        kept: Option<Place>,
        tall: f32,
    ) -> Option<Place> {
        let there = format!("on {}", self.peer);
        let two = Two {
            texts,
            rows: &self.shown.rows,
            runs: &self.runs,
            names,
            whose: ["here", there.as_str()],
        };
        let bottom = ui.cursor().top() + tall;
        let last = last_room(ui);
        let seen = last.unwrap_or_else(|| Room::new(ui, &two, tall));
        let place = kept.unwrap_or_else(|| Place::opening(ui, &two, &seen));
        let differs = self.differs.as_deref().filter(|_| self.beside);
        let asked = file_diffs::bar(ui, &two, &seen, differs, place);
        let left = (bottom - ui.cursor().top()).max(2.0 * ROW);
        let room = Room::new(ui, &two, left);
        if last != Some(room) {
            ui.data_mut(|d| d.insert_temp(room_id(), room));
            // The frame a sheet opens in goes unseen: the next has it right.
            if ui.is_visible() {
                super::rows::again(ui.ctx(), "the copies got other room");
            }
        }
        // A button's place wins over where the panes were.
        let moved = side_by_side(ui, &two, asked.unwrap_or(place), &room);
        Some(asked.unwrap_or(moved)).filter(|next| *next != place)
    }
}

/// The room two copies had when they were last drawn, for what goes over
/// them: the headers, and the buttons that move them.
fn last_room(ui: &Ui) -> Option<Room> {
    ui.data(|d| d.get_temp(room_id()))
}

fn room_id() -> Id {
    Id::unique("file view, the room for two copies")
}

/// A pane's lines, called `name`, or what stands in for them. Returns the
/// scroll offset a pane of lines moved to.
fn content(
    ui: &mut Ui,
    pane: &Result<Pane, String>,
    name: &str,
    offset: Vec2,
    height: f32,
) -> Option<Vec2> {
    let pal = Palette::of(ui.ctx());
    match pane {
        Err(why) => {
            widgets::error_text(ui, why);
            None
        }
        Ok(Pane {
            body: Body::Binary,
            size: n,
            ..
        }) => {
            let why = format!(
                "This copy isn't text, so it can't be shown. It is {}.",
                size(*n)
            );
            ui.add(egui::Label::new(RichText::new(why).color(pal.muted())).wrap());
            None
        }
        Ok(Pane {
            body: Body::Text(t),
            ..
        }) if t.is_empty() => {
            widgets::muted(ui, "This copy is empty.");
            None
        }
        Ok(Pane {
            body: Body::Text(t),
            ..
        }) => Some(single(ui, t, name, offset, height)),
    }
}
