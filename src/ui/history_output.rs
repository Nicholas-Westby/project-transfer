//! What one run of a command printed, over the command's history. It can be
//! long, so it has a sheet to itself, where one bar moves it.

use super::command_output::{copied, lines, say_copied};
use super::history::{date_time, head, title};
use super::theme::Palette;
use super::{dialogs, links, sheet_room, widgets};
use crate::core::PastRun;
use egui::{Frame, Margin, Ui};
use uuid::Uuid;

/// Around the lines, in their box: their ring goes further out sideways than
/// up and down.
const PAD: Margin = Margin::symmetric(12, 10);
/// The least room the box keeps in a window too short for more: three
/// lines.
const LEAST: f32 = 3. * 23. + 2. * PAD.top as f32;

/// Draws what `run` printed, the `n`th run of the command `label`. `last`
/// is the run whose output was copied last. Returns whether to go back to
/// the history.
pub(super) fn sheet(
    ui: &Ui,
    last: &mut Option<Uuid>,
    run: &PastRun,
    n: usize,
    label: &str,
) -> bool {
    let wide = dialogs::wide(ui);
    let r = dialogs::sheet(ui, ("run output", run.id), wide, true, |ui| {
        let compact = title(ui, "Output", "of", label);
        let about = |ui: &mut Ui| {
            if compact {
                ui.strong(label);
            }
            head(ui, run);
            widgets::muted(ui, &run.source);
            if run.output.cut() {
                widgets::small_muted(
                    ui,
                    "The start of this output exceeded the history limit and was dropped.",
                );
            }
            ui.add_space(4.);
        };
        sheet_room::split(ui, "About this run", (LEAST, 0.0), about, |ui, tall| {
            Frame::new()
                .fill(Palette::of(ui.ctx()).field)
                .inner_margin(PAD)
                .corner_radius(5)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let name = format!("Output of run {n} at {}", date_time(run.at_ms));
                    lines(ui, "output", &name, tall - PAD.sum().y, run.output.lines());
                });
        });
        ui.add_space(12.);
        let copied_now = *last == Some(run.id);
        let status = |ui: &mut Ui| {
            if copied_now {
                say_copied(ui);
            }
        };
        dialogs::status_row(ui, status, |ui| {
            ui.spacing_mut().item_spacing.x = links::gap(ui);
            if widgets::quiet(ui, "Copy output", None).clicked() {
                ui.ctx().copy_text(copied(run.output.lines()));
                *last = Some(run.id);
            }
            ui.button("Back to history").clicked()
        })
    });
    r.inner || r.dismissed
}
