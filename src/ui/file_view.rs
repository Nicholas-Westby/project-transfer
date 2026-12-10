//! The viewer over a transfer's preview: one file, as each computer has
//! it.

use super::dialogs;
use super::file_notes::{alike_note, endings_note, note, text_of};
use super::file_panes::{side_by_side, single};
use super::preview::Tick;
use super::theme::Palette;
use super::widgets::{self, ago};
use crate::core::Action;
use crate::model::Direction;
use crate::transfer::projects::now_ms;
use crate::units::size;
use crate::viewer::text::Body;
use crate::viewer::{Copies, FileView, Pane, Shown};
use egui::{Color32, Id, RichText, Ui, Vec2};

/// Room the sheet keeps around the panes for its title, notes, headers and
/// button, so the button stays in the window.
const AROUND_PANES: f32 = 330.0;

/// Which computer's copy a pane shows.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Here,
    There,
}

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
    let wide = (ui.ctx().content_rect().width() - 96.0).max(400.0);
    let title = match folder {
        Some(folder) => format!("{} in {folder}", view.ask.rel),
        None => view.ask.rel.clone(),
    };
    let unticked = tick.is_some_and(|t| t != Tick::On);
    let mut ticked = None;
    let r = dialogs::sheet(ui, "file_view", wide, true, |ui| {
        dialogs::sheet_title(ui, &title);
        match &view.shown {
            None => loading(ui, view.ask.copies, peer),
            Some(shown) => body(ui, view, shown, direction, peer, unticked),
        }
        if let Some(t) = tick {
            ticked = include_box(ui, t, direction);
        }
        ui.add_space(12.0);
        dialogs::right_row(ui, |ui| widgets::primary(ui, "Close").clicked()).inner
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
    ui.add_space(8.0);
    let label = format!("Include this file in the {verb}");
    let r = ui
        .add_enabled(tick != Tick::Under, egui::Checkbox::new(&mut on, label))
        .on_disabled_hover_text("The folder it is in is unticked.");
    r.changed().then_some(on)
}

fn loading(ui: &mut Ui, copies: Copies, peer: &str) {
    let what = match (copies.here(), copies.there()) {
        (true, true) => format!("Reading the file here and on {peer}…"),
        (false, _) => format!("Reading the file on {peer}…"),
        (true, false) => "Reading the file here…".to_string(),
    };
    ui.horizontal(|ui| {
        ui.spinner();
        widgets::muted(ui, what);
    });
}

fn body(
    ui: &mut Ui,
    view: &FileView,
    shown: &Shown,
    direction: Direction,
    peer: &str,
    unticked: bool,
) {
    let copies = view.ask.copies;
    let endings = endings_note(shown, peer);
    let alike = alike_note(shown, endings.is_some()).map(String::from);
    for line in [note(copies, direction, peer, unticked), endings, alike]
        .into_iter()
        .flatten()
    {
        ui.add(egui::Label::new(RichText::new(line).color(Palette::of(ui.ctx()).muted())).wrap());
    }
    ui.add_space(6.0);
    let height = (ui.ctx().content_rect().height() - AROUND_PANES).max(160.0);
    // Each opening starts at the top, even of a file opened before.
    let id = Id::unique(("file_view_scroll", view.opened));
    let offset = ui
        .ctx()
        .data(|d| d.get_temp::<Vec2>(id))
        .unwrap_or_default();
    let rel = &view.ask.rel;
    let names = [format!("{rel} here"), format!("{rel} on {peer}")];
    let names = [names[0].as_str(), names[1].as_str()];
    let next = match (&shown.here, &shown.there) {
        (Some(here), Some(there)) => {
            ui.columns(2, |cols| {
                header(
                    &mut cols[0],
                    Side::Here,
                    here,
                    view,
                    direction,
                    peer,
                    unticked,
                );
                header(
                    &mut cols[1],
                    Side::There,
                    there,
                    view,
                    direction,
                    peer,
                    unticked,
                );
            });
            match (text_of(here), text_of(there)) {
                (Some(a), Some(b)) => side_by_side(ui, a, b, &shown.rows, names, offset, height),
                _ => {
                    let mut next = offset;
                    ui.columns(2, |cols| {
                        for ((ui, pane), name) in cols.iter_mut().zip([here, there]).zip(names) {
                            next = content(ui, pane, name, offset, height).unwrap_or(next);
                        }
                    });
                    next
                }
            }
        }
        (Some(here), None) if shown.waiting => {
            let mut next = offset;
            ui.columns(2, |cols| {
                header(
                    &mut cols[0],
                    Side::Here,
                    here,
                    view,
                    direction,
                    peer,
                    unticked,
                );
                next = content(&mut cols[0], here, names[0], offset, height).unwrap_or(offset);
                cols[1].horizontal(|ui| {
                    ui.spinner();
                    widgets::muted(ui, format!("Reading the copy on {peer}…"));
                });
            });
            next
        }
        (Some(only), None) | (None, Some(only)) => {
            let side = if shown.here.is_some() {
                Side::Here
            } else {
                Side::There
            };
            header(ui, side, only, view, direction, peer, unticked);
            let name = if side == Side::Here {
                names[0]
            } else {
                names[1]
            };
            content(ui, only, name, offset, height).unwrap_or(offset)
        }
        (None, None) => offset,
    };
    if next != offset {
        ui.ctx().data_mut(|d| d.insert_temp(id, next));
        // The other pane catches up on the next frame.
        ui.ctx().request_repaint();
    }
}

/// One copy's name, size, age and what the transfer does to it.
fn header(
    ui: &mut Ui,
    side: Side,
    pane: &Result<Pane, String>,
    view: &FileView,
    direction: Direction,
    peer: &str,
    unticked: bool,
) {
    let pal = Palette::of(ui.ctx());
    let name = match side {
        Side::Here => "Here".to_string(),
        Side::There => format!("On {peer}"),
    };
    let (role, color) = role(view.ask.copies, side, direction, unticked, &pal);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).strong().color(pal.ink));
        if let Ok(p) = pane {
            let when = ago(now_ms(), p.mtime_ms);
            widgets::small_muted(ui, format!("{}, modified {when}", size(p.size)));
        }
        ui.label(RichText::new(role).small().strong().color(color));
    });
    if let Ok(p) = pane
        && p.cut
    {
        let first = size(p.shown);
        widgets::small_muted(
            ui,
            format!("Showing the first {first} of {}.", size(p.size)),
        );
    }
}

/// What the transfer does to the copy on `side`; nothing when the file is
/// `unticked`.
fn role(
    copies: Copies,
    side: Side,
    direction: Direction,
    unticked: bool,
    pal: &Palette,
) -> (&'static str, Color32) {
    let source = matches!(
        (side, direction),
        (Side::Here, Direction::Push) | (Side::There, Direction::Pull)
    );
    match copies {
        Copies::SameContent => ("Same content", pal.muted()),
        _ if unticked && source => ("Not sent", pal.muted()),
        _ if unticked => ("Stays as it is", pal.muted()),
        _ if source => ("Sent", pal.route),
        Copies::Both => ("Replaced", pal.changed),
        Copies::Here | Copies::There => ("Removed", pal.removed),
    }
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
