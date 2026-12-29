//! The viewer over a transfer's preview: one file, as each computer has
//! it.

use super::file_copies::Copied;
use super::file_foot::{Asks, Foot};
use super::file_header;
use super::file_line::ROW;
use super::preview::Tick;
use super::{dialogs, said, sheet_room, sheets};
use crate::core::Action;
use crate::model::Direction;
use crate::viewer::{Copies, FileView};
use egui::Ui;

/// The least room the copies keep in a window too short for more: four
/// lines, the bar that moves them sideways and the buttons over them.
const LEAST: f32 = 4.0 * ROW + 54.0;

/// What the viewer is over, and what that says of its file.
pub struct Over<'a> {
    /// Where the transfer goes.
    pub direction: Direction,
    pub peer: &'a str,
    /// The file's folder, when the project has several.
    pub folder: Option<&'a str>,
    /// The box of the file's line.
    pub tick: Option<Tick>,
    /// Long lines go on in the next row.
    pub wrap: bool,
}

/// Draws the viewer for `view`. Returns what it asks of the core: to close,
/// on Close, Escape or a click beside it, to tick or untick the file, or to
/// have long lines another way.
pub fn sheet(ui: &mut Ui, view: &FileView, over: &Over<'_>) -> Option<Action> {
    let Over {
        direction,
        peer,
        tick,
        wrap,
        ..
    } = *over;
    let title = match over.folder {
        Some(folder) => format!("{} in {folder}", view.ask.rel),
        None => view.ask.rel.clone(),
    };
    let unticked = tick.is_some_and(|t| t != Tick::On);
    let reading = view.shown.as_ref().is_none_or(|s| s.waiting);
    sheets::fills(ui.ctx(), reading);
    let r = dialogs::sheet(ui, "file_view", dialogs::wide(ui), true, |ui| {
        file_header::title(ui, &title);
        let of = |shown| Copied::new(ui, view, shown, (direction, unticked), peer, wrap);
        let copied = view.shown.as_deref().map(of);
        let foot = Foot {
            include: tick.map(|t| (t, direction)),
            wrap: copied
                .as_ref()
                .is_none_or(Copied::has_lines)
                .then_some(wrap),
        };
        let more = foot.more(ui);
        match copied {
            None => dialogs::sheet_body_over(ui, more, |ui| loading(ui, view.ask.copies, peer)),
            // The lines get the room the rest leaves, and only they scroll.
            Some(c) if c.has_lines() => {
                let name = "About these copies";
                let (about, copies) = (|ui: &mut Ui| c.about(ui), |ui: &mut Ui, h| c.copies(ui, h));
                // Each opening starts anew, what is over the lines too.
                ui.push_id(view.opened, |ui| {
                    sheet_room::split(ui, name, (LEAST, more), about, copies)
                });
            }
            Some(c) => dialogs::sheet_body_over(ui, more, |ui| {
                c.about(ui);
                c.copies(ui, 0.0);
            }),
        }
        ui.add_space(12.0);
        foot.show(ui)
    });
    match r.inner {
        Some(Asks::Include(ticked)) => Some(Action::Tick {
            project: view.ask.project,
            folder: view.ask.folder,
            rel: view.ask.rel.clone(),
            ticked,
        }),
        Some(Asks::Wrap(on)) => Some(Action::WrapLines(on)),
        Some(Asks::Close) => Some(Action::CloseFile),
        None => r.dismissed.then_some(Action::CloseFile),
    }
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
pub(super) mod tests;
