//! What a command printed and how its run stands, under the command's row:
//! one run here, for this computer's user or for another computer, or one
//! on another computer.

use super::output_reveal::Panel;
use super::run_status::{status, tick};
use super::theme::{self, Palette};
use super::widgets::{self, mono};
use super::{links, rows, said};
use crate::core::{CommandRun, RunStatus};
use egui::{Frame, Margin, RichText, ScrollArea, Ui};

/// Room left of each output line for the mark of error output.
const GUTTER: i8 = 10;

/// Draws `run` of the command `label`, which happens on the computer
/// named `on` when it isn't this one.
pub(super) fn output_panel(
    ui: &mut Ui,
    view: &mut super::View,
    panel: Panel,
    label: &str,
    run: &CommandRun,
    on: Option<&str>,
) {
    if view.hidden_output.contains(&run.id) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = links::gap(ui);
            if toggle(ui, label, false) {
                view.hidden_output.remove(&run.id);
            }
            if run.status == RunStatus::Running {
                let said = widgets::small_muted(ui, status(run, on));
                tick(ui, &said, &run.clock);
            }
        });
        return;
    }
    let pal = Palette::of(ui.ctx());
    let output = Frame::new()
        .fill(pal.field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ends = rows::Ends::new(ui, ("output", panel));
            super::scroll::text(
                ui,
                ("output", panel),
                &format!("Output of {label}"),
                ScrollArea::vertical()
                    .max_height(120.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, true]),
                |ui| {
                    for line in &run.lines {
                        let color = if line.stderr { pal.changed } else { pal.ink };
                        // A gutter on every line, where a bar marks what the
                        // command wrote as an error: its colour alone was
                        // all that told it.
                        let gutter = Margin {
                            left: GUTTER,
                            ..Margin::ZERO
                        };
                        Frame::new().inner_margin(gutter).show(ui, |ui| {
                            let r = ui.label(mono(&line.text).color(color));
                            if line.stderr {
                                super::marks::error_line(ui, r.rect);
                                let said = format!("Error output: {}", line.text);
                                super::said::label(&r, &said);
                            }
                        });
                    }
                },
            );
            ui.add_space(4.0);
            if let Some(input) = &run.input {
                view.replies
                    .entry(input.id)
                    .or_default()
                    .field(ui, input, label);
            }
            let color = match &run.status {
                RunStatus::Exited(Some(0)) => pal.added,
                RunStatus::Exited(Some(_)) | RunStatus::Failed(_) => pal.removed,
                RunStatus::Running | RunStatus::Exited(None) => pal.muted(),
            };
            let text = status(run, on);
            // A long failure wraps beside the button rather than past it.
            let (_, hide) = ends.wrap().spacing(links::gap(ui)).show(
                ui,
                |ui| {
                    let said = ui.label(RichText::new(text).small().color(color));
                    if run.status == RunStatus::Running {
                        tick(ui, &said, &run.clock);
                    }
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    if !run.lines.is_empty() {
                        let copy = widgets::quiet(ui, "Copy output", None);
                        if said::named(copy, &format!("Copy output of {label}")).clicked() {
                            ui.ctx().copy_text(copied(run));
                        }
                    }
                    run.status != RunStatus::Running && toggle(ui, label, true)
                },
            );
            hide
        });
    view.reveal_panel(ui, panel, run, output.response.rect);
    if output.inner {
        view.hidden_output.insert(run.id);
    }
}

fn toggle(ui: &mut Ui, label: &str, open: bool) -> bool {
    let verb = if open { "Hide output" } else { "Show output" };
    let r = said::named(
        widgets::quiet(ui, verb, None),
        &format!("{verb} of {label}"),
    );
    said::expanded(&r, open);
    said::expansion(ui.ctx(), r.id).map_or_else(|| r.clicked(), |want| want != open)
}

fn copied(run: &CommandRun) -> String {
    run.lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_includes_both_streams_in_order_and_no_status() {
        let mut run = CommandRun::started(None);
        for (stderr, text) in [
            (false, "one"),
            (true, "error"),
            (false, ""),
            (false, "three"),
        ] {
            run.push(crate::core::OutputLine {
                stderr,
                text: text.into(),
            });
        }
        assert_eq!(copied(&run), "one\nerror\n\nthree");
    }
}
