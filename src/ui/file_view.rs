//! The viewer over a transfer's preview or a project's page: one file, as
//! each computer has it.

use super::file_copies::Copied;
use super::file_foot::{Asks, Foot};
use super::file_header;
use super::file_line::ROW;
use super::file_steps::Steps;
use super::pictures::actual;
use super::preview::Tick;
use super::{dialogs, said, sheet_room, sheets, steady};
use crate::viewer::{Copies, FileView};
use egui::Ui;

/// The least room the copies keep in a window too short for more: four
/// lines, the bar that moves them sideways and the buttons over them.
const LEAST: f32 = 4.0 * ROW + 54.0;
/// The same for pictures, with what is said between them and the buttons.
const LEAST_OF_PICTURES: f32 = 160.0;

/// What the viewer is over, and what that says of its file.
#[derive(Default)]
pub struct Over<'a> {
    pub peer: &'a str,
    /// The file's folder, when the project has several.
    pub folder: Option<&'a str>,
    /// The box of the file's line.
    pub tick: Option<Tick>,
    /// Long lines go on in the next row.
    pub wrap: bool,
    /// The files beside it in its list.
    pub steps: Steps,
    /// The file before it, which stays in sight for the moment this one is
    /// read.
    pub still: Option<FileView>,
}

/// Draws the viewer for `view`. Returns what its user asks for: to close it,
/// on Close, Escape or a click beside it, or what its controls do.
pub fn sheet(ui: &mut Ui, view: &FileView, over: &Over<'_>) -> Option<Asks> {
    let Over {
        peer, tick, wrap, ..
    } = *over;
    let title = match over.folder {
        Some(folder) => format!("{} in {folder}", view.ask.rel),
        None => view.ask.rel.clone(),
    };
    let unticked = tick.is_some_and(|t| t != Tick::On);
    let reading = view.shown.as_ref().is_none_or(|s| s.waiting);
    sheets::fills(ui.ctx(), reading);
    let r = dialogs::sheet(ui, "file_view", dialogs::wide(ui), true, |ui| {
        let go = file_header::title(ui, &title, &over.steps).cloned();
        let shows = over.still.as_ref().unwrap_or(view);
        let copied = Copied::new(ui, shows, peer, unticked, wrap);
        let foot = Foot {
            include: tick.zip(view.ask.opener.way()),
            wrap: copied
                .as_ref()
                .is_none_or(Copied::has_lines)
                .then_some(wrap),
            actual: copied
                .as_ref()
                .is_some_and(Copied::has_pictures)
                .then(|| actual::on(ui)),
        };
        let more = foot.more(ui);
        // While the next file is read the sheet stays as tall as it was:
        // it would fold and open again, and its buttons with it.
        let room = dialogs::body_area(ui).1 - more;
        let loads = (copied.is_none(), room);
        steady::body(ui, "the viewer", loads, |ui| match copied {
            None => dialogs::sheet_body_over(ui, more, |ui| loading(ui, view.ask.copies, peer)),
            Some(c) => {
                let name = "About these copies";
                let (about, copies) = (|ui: &mut Ui| c.about(ui), |ui: &mut Ui, h| c.copies(ui, h));
                // Each opening starts anew, what is over the copies too.
                ui.push_id(shows.opened, |ui| {
                    let least = LEAST_OF_PICTURES;
                    // What scrolls by itself, such as lines, gets the room
                    // the rest leaves, and nothing else goes round it.
                    match (c.has_lines(), foot.actual) {
                        (true, _) => sheet_room::split(ui, name, (LEAST, more), about, copies),
                        (false, Some(true)) => {
                            let least = (least, least, more);
                            sheet_room::split_down_to(ui, name, least, about, copies);
                        }
                        (false, Some(false)) => {
                            sheet_room::whole(ui, (least, more), about, copies);
                        }
                        (false, None) => dialogs::sheet_body_over(ui, more, |ui| {
                            about(ui);
                            copies(ui, 0.0);
                        }),
                    }
                });
            }
        });
        ui.add_space(12.0);
        foot.show(ui).or(go.map(Asks::Go))
    });
    r.inner.or(r.dismissed.then_some(Asks::Close))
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
