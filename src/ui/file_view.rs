//! The viewer over a transfer's preview: one file, as each computer has
//! it.

use super::file_copies::Copied;
use super::file_header;
use super::file_line::ROW;
use super::preview::Tick;
use super::tips::Tips as _;
use super::{dialogs, said, sheet_room, sheets, tick_mark, widgets};
use crate::core::Action;
use crate::model::Direction;
use crate::viewer::{Copies, FileView};
use egui::Ui;

/// The least room the copies keep in a window too short for more: four
/// lines, the bar that moves them sideways and the buttons over them.
const LEAST: f32 = 4.0 * ROW + 54.0;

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
    let reading = view.shown.as_ref().is_none_or(|s| s.waiting);
    sheets::fills(ui.ctx(), reading);
    let r = dialogs::sheet(ui, "file_view", dialogs::wide(ui), true, |ui| {
        file_header::title(ui, &title);
        let of = |shown| Copied::new(ui, view, shown, (direction, unticked), peer);
        let copied = view.shown.as_deref().map(of);
        match copied {
            None => dialogs::sheet_body(ui, |ui| loading(ui, view.ask.copies, peer)),
            // The lines get the room the rest leaves, and only they scroll.
            Some(c) if c.has_lines() => {
                let name = "About these copies";
                let (about, copies) = (|ui: &mut Ui| c.about(ui), |ui: &mut Ui, h| c.copies(ui, h));
                // Each opening starts anew, what is over the lines too.
                ui.push_id(view.opened, |ui| {
                    sheet_room::split(ui, name, LEAST, about, copies)
                });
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
    });
    tick_mark::note(ui, &r);
    let r = r.off("The folder it is in is unticked.");
    r.changed().then_some(on)
}

fn loading(ui: &mut Ui, copies: Copies, peer: &str) {
    let what = match (copies.here(), copies.there()) {
        (true, true) => format!("Reading the file here and on {peer}…"),
        (false, _) => format!("Reading the file on {peer}…"),
        (true, false) => "Reading the file here…".to_string(),
    };
    said::busy(ui, what);
}

#[cfg(test)]
#[path = "file_view_tests.rs"]
mod tests;
