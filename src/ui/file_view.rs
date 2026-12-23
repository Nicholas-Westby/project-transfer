//! The viewer over a transfer's preview: one file, as each computer has
//! it.

use super::file_diffs;
use super::file_header::{Side, header};
use super::file_notes::{alike_note, endings_note, note, text_of};
use super::file_pair::{Room, side_by_side};
use super::file_panes::{ROW, single};
use super::preview::Tick;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{dialogs, said, sheet_room, tick_mark, widgets};
use crate::core::Action;
use crate::model::Direction;
use crate::units::size;
use crate::viewer::text::{Body, Text};
use crate::viewer::{Copies, FileView, Pane, Shown};
use egui::{Id, RichText, Ui, Vec2};

/// The least room the copies keep in a window too short for more: four
/// lines, the bar that moves them sideways and the buttons over them.
const LEAST: f32 = 4.0 * ROW + 50.0;

/// Draws the viewer for `view` over a preview going `direction`; `folder`
/// names the file's folder when the project has several, and `tick` is
/// its line's box. Returns what it asks of the core: to close, on Close,
/// Escape or a click beside it, or to tick or untick the file.
pub fn sheet(
    ui: &mut Ui,
    view: &FileView,
    direction: Direction,
    peer: &str,
    folder: Option<&str>,
    tick: Option<Tick>,
) -> Option<Action> {
    let title = match folder {
        Some(folder) => format!("{} in {folder}", view.ask.rel),
        None => view.ask.rel.clone(),
    };
    let unticked = tick.is_some_and(|t| t != Tick::On);
    let mut ticked = None;
    let r = dialogs::sheet(ui, "file_view", dialogs::wide(ui), true, |ui| {
        dialogs::sheet_title(ui, &title);
        let copied = view.shown.as_deref().map(|shown| {
            let runs = file_diffs::runs(&shown.rows);
            let differs = file_diffs::sentence(&shown.rows, &runs, peer);
            Copied {
                view,
                shown,
                direction,
                peer,
                unticked,
                beside: file_diffs::fits(ui, &differs),
                differs: (!runs.is_empty()).then_some(differs),
            }
        });
        match copied {
            None => dialogs::sheet_body(ui, |ui| loading(ui, view.ask.copies, peer)),
            // The lines get the room the rest leaves, and only they scroll.
            Some(c) if has_lines(c.shown) => {
                let name = "About these copies";
                sheet_room::split(ui, name, LEAST, |ui| c.about(ui), |ui, h| c.copies(ui, h));
            }
            Some(c) => dialogs::sheet_body(ui, |ui| {
                c.about(ui);
                c.copies(ui, 0.0);
            }),
        }
        ui.add_space(12.0);
        let include = |ui: &mut Ui| {
            if let Some(t) = tick {
                ticked = include_box(ui, t, direction);
            }
        };
        dialogs::status_row(ui, include, |ui| widgets::primary(ui, "Close").clicked())
    });
    if let Some(on) = ticked {
        return Some(Action::Tick {
            project: view.ask.project,
            folder: view.ask.folder,
            rel: view.ask.rel.clone(),
            ticked: on,
        });
    }
    (r.inner || r.dismissed).then_some(Action::CloseFile)
}

/// The file's box, as its line has it. Returns true to tick it or false
/// to untick it once changed.
fn include_box(ui: &mut Ui, tick: Tick, direction: Direction) -> Option<bool> {
    let verb = match direction {
        Direction::Push => "push",
        Direction::Pull => "pull",
    };
    let mut on = tick == Tick::On;
    let label = format!("Include this file in the {verb}");
    let ticked = on;
    // `tick_mark::checkbox` has no off state; this fills the box as it does.
    #[allow(clippy::disallowed_methods)]
    let r = tick_mark::filled_if(ui, ticked, |ui| {
        ui.add_enabled(tick != Tick::Under, egui::Checkbox::new(&mut on, label))
    })
    .off("The folder it is in is unticked.");
    r.changed().then_some(on)
}

fn loading(ui: &mut Ui, copies: Copies, peer: &str) {
    let what = match (copies.here(), copies.there()) {
        (true, true) => format!("Reading the file here and on {peer}…"),
        (false, _) => format!("Reading the file on {peer}…"),
        (true, false) => "Reading the file here…".to_string(),
    };
    ui.horizontal(|ui| {
        said::busy(ui);
        widgets::muted(ui, what);
    });
}

/// Whether any lines show, which take all the room there is.
fn has_lines(shown: &Shown) -> bool {
    let copies = [&shown.here, &shown.there].into_iter().flatten();
    copies.filter_map(text_of).any(|t| !t.is_empty())
}

/// The copies the sheet shows, and what the transfer does to them.
struct Copied<'a> {
    view: &'a FileView,
    shown: &'a Shown,
    direction: Direction,
    peer: &'a str,
    unticked: bool,
    /// The sentence on what differs, and whether it fits beside its
    /// buttons. If not, it goes over them with the rest of what is said.
    differs: Option<String>,
    beside: bool,
}

impl Copied<'_> {
    /// What the transfer does to the file, what the copies differ in that
    /// their lines don't show, and whose each copy is.
    fn about(&self, ui: &mut Ui) {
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
    fn copies(&self, ui: &mut Ui, tall: f32) {
        // Each opening starts at the top, even of a file opened before.
        let id = Id::unique(("file_view_scroll", self.view.opened));
        let offset: Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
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
        if let Some(next) = next.filter(|next| *next != offset) {
            ui.data_mut(|d| d.insert_temp(id, next));
            // What was drawn before the lines moved catches up.
            ui.ctx().request_repaint();
        }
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
        let rows = &self.shown.rows;
        let bottom = ui.cursor().top() + tall;
        let last = last_room(ui);
        let end = last.map_or(f32::INFINITY, |r| r.end());
        let differs = self.differs.as_deref().filter(|_| self.beside);
        let asked = file_diffs::bar(ui, rows, differs, offset, end);
        let left = (bottom - ui.cursor().top()).max(2.0 * ROW);
        let room = Room::new(ui, texts, rows.len(), left);
        if last != Some(room) {
            ui.data_mut(|d| d.insert_temp(room_id(), room));
            // The frame a sheet opens in goes unseen: the next has it right.
            if ui.is_visible() {
                super::rows::again(ui.ctx(), "the copies got other room");
            }
        }
        // A button's place wins over where the panes were.
        let at = asked.unwrap_or(offset);
        let there = format!("on {}", self.peer);
        let whose = ["here", there.as_str()];
        let moved = side_by_side(ui, texts, rows, names, whose, at, &room);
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

#[cfg(test)]
#[path = "file_view_tests.rs"]
mod tests;
