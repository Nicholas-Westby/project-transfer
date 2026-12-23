//! What the viewer shows of a file's copies: what is said of them, whose
//! each is, and their lines, which open at the first difference.

use super::file_diffs;
use super::file_header::{Side, header};
use super::file_notes::{alike_note, endings_note, note, text_of};
use super::file_pair::{Room, Two, side_by_side};
use super::file_panes::{ROW, single};
use super::theme::Palette;
use super::{said, widgets};
use crate::model::Direction;
use crate::units::size;
use crate::viewer::text::{Body, Text};
use crate::viewer::{FileView, Pane, Shown};
use egui::{Id, RichText, Ui, Vec2, vec2};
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
        let differs = file_diffs::sentence(&shown.rows, &runs, peer);
        Copied {
            view,
            shown,
            direction: way.0,
            peer,
            unticked: way.1,
            beside: file_diffs::fits(ui, &differs),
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
        let alike = alike_note(shown, endings.is_some()).map(String::from);
        let muted = Palette::of(ui.ctx()).muted();
        let differs = self.differs.clone().filter(|_| !self.beside);
        for line in [note, endings, alike, differs].into_iter().flatten() {
            ui.add(egui::Label::new(RichText::new(line).color(muted)).wrap());
        }
        ui.add_space(6.0);
        match (&shown.here, &shown.there) {
            (Some(here), Some(there)) => {
                // Over their copies, beside which there may be a bar.
                let beside = last_room(ui).map_or(0.0, |r| r.beside());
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
                cols[1].horizontal(|ui| {
                    said::busy(ui);
                    widgets::muted(ui, format!("Reading the copy on {peer}…"));
                });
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
        let kept: Option<Vec2> = ui.data(|d| d.get_temp(id));
        let offset = kept.unwrap_or_else(|| self.start(ui));
        let rel = &self.view.ask.rel;
        let names = [format!("{rel} here"), format!("{rel} on {}", self.peer)];
        let names = [names[0].as_str(), names[1].as_str()];
        let one = |ui: &mut Ui, pane, name| content(ui, pane, name, offset, tall);
        let next = match (&self.shown.here, &self.shown.there) {
            (Some(here), Some(there)) => match text_of(here).zip(text_of(there)) {
                Some((a, b)) => Some(self.both(ui, [a, b], names, offset, tall)),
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
        if let Some(next) = next.filter(|next| *next != offset && ui.is_visible()) {
            ui.data_mut(|d| d.insert_temp(id, next));
            // What was drawn before the lines moved catches up.
            ui.ctx().request_repaint();
        }
    }

    /// Where the copies are until someone moves them.
    fn start(&self, ui: &Ui) -> Vec2 {
        let y = last_room(ui).map_or(0.0, |r| file_diffs::opening(&self.runs, r.view(), r.end()));
        vec2(0.0, y)
    }

    /// Both copies side by side, called `names`, in `tall` points with the
    /// buttons over them. Returns where they are scrolled to now.
    fn both(
        &self,
        ui: &mut Ui,
        texts: [&Text; 2],
        names: [&str; 2],
        offset: Vec2,
        tall: f32,
    ) -> Vec2 {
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
        let end = last.map_or(f32::INFINITY, |r| r.end());
        let differs = self.differs.as_deref().filter(|_| self.beside);
        let asked = file_diffs::bar(ui, two.runs, differs, offset, end);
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
        let at = asked.unwrap_or(offset);
        let moved = side_by_side(ui, &two, at, &room);
        asked.unwrap_or(moved)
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
