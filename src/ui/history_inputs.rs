//! What went with a run, in the history of its command: the values as the
//! command got them, and each file as the sheets that start a run show it.

use super::file_preview::{self, Card, Known, Opened};
use super::proposal::text;
use super::theme::{self, Palette};
use super::widgets;
use crate::core::{Kept, PREVIEWS, PastFile, PastRun};
use crate::proposals::fold::Reader;
use egui::{Frame, Response, Ui};

/// Draws what went with `run`, of whose files those `opened` show in place.
pub(super) fn show(ui: &mut Ui, run: &PastRun, opened: &mut Opened) -> Response {
    let all = ui.scope(|ui| {
        if !run.parameters.is_empty() {
            values(ui, &run.parameters);
        }
        files(ui, &run.files, opened);
    });
    all.response
}

fn values(ui: &mut Ui, all: &[(String, String)]) {
    let frame = Frame::new()
        .fill(Palette::of(ui.ctx()).field)
        .inner_margin(10)
        .corner_radius(theme::form(ui.ctx()).radius);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (var, value) in all {
            let line = format!("{var} = {value}");
            text::words(ui, &text::folded(ui, &line, Reader::Person));
        }
    });
}

/// The files of each input under its name.
fn files(ui: &mut Ui, all: &[PastFile], opened: &mut Opened) {
    let mut n = 0;
    for of_one in all.chunk_by(|a, b| a.input == b.input) {
        ui.add_space(6.0);
        widgets::small_muted(ui, &of_one[0].input);
        for file in of_one {
            let known = match file.kept() {
                Kept::Soon => Known::Soon,
                Kept::Preview(preview) => Known::Here(preview),
                Kept::Nothing | Kept::Dropped => Known::Nothing,
            };
            if all.len() == 1 {
                opened.alone(&known);
            }
            let card = Card {
                name: &file.name,
                of: &file.input,
                size: file.size,
                place: None,
                path: None,
                known,
            };
            ui.add_space(4.0);
            file_preview::card(ui, n, &card, opened);
            n += 1;
        }
    }
    if all.len() > PREVIEWS {
        widgets::small_muted(
            ui,
            format!("Only the first {PREVIEWS} files have a preview."),
        );
    }
    if all.iter().any(|f| matches!(f.kept(), Kept::Dropped)) {
        widgets::small_muted(ui, "Previews were dropped to make room for newer runs.");
    }
}
