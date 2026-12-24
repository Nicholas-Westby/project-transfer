//! What a command printed and how its run stands, under the command's row:
//! one run here, for this computer's user or for another computer, or one
//! on another computer.

use super::output_reveal::Panel;
use super::run_status::{color, status, tick};
use super::theme::{self, Palette};
use super::widgets::{self, mono};
use super::{links, rows, said};
use crate::core::{CommandRun, OutputLine, RunStatus};
use egui::{Frame, Margin, RichText, ScrollArea, Ui};
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

/// Room left of each output line for the mark of error output, and of what
/// is under the output, which lines up with it.
const GUTTER: Margin = Margin {
    left: 10,
    ..Margin::ZERO
};
/// The most of the window's height that an output takes under its row.
const SHARE: f32 = 1.0 / 3.0;
/// The most room the words on a run need beside the buttons: that of
/// "Finished with exit code 0 in 5m25s400ms · asked by Desktop". Longer
/// ones, such as why it failed, go on under themselves there.
const BESIDE: f32 = 360.0;
const COPIED: &str = "Copied.";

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
    let output = Frame::new()
        .fill(Palette::of(ui.ctx()).field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let printed = run.lines.iter().map(Arc::as_ref);
            let name = format!("Output of {label}");
            let tall = (ui.ctx().content_rect().height() * SHARE).round();
            lines(ui, ("output", panel), &name, tall, printed);
            ui.add_space(4.0);
            let under = |ui: &mut Ui| {
                if let Some(input) = &run.input {
                    let reply = view.replies.entry(input.id).or_default();
                    reply.field(ui, input, label);
                }
                foot(ui, &mut view.copied_output, panel, label, run, on)
            };
            Frame::new().inner_margin(GUTTER).show(ui, under).inner
        });
    view.reveal_panel(ui, panel, run, output.response.rect);
    if output.inner {
        view.hidden_output.insert(run.id);
    }
}

/// The line under an output: how the run stands, and what can be done with
/// the output beside that or, where there is no room, under it. `last` is
/// the run whose output was copied last. Returns whether to hide this one.
fn foot(
    ui: &mut Ui,
    last: &mut Option<uuid::Uuid>,
    panel: Panel,
    label: &str,
    run: &CommandRun,
    on: Option<&str>,
) -> bool {
    let gap = links::gap(ui);
    let color = color(run, Palette::of(ui.ctx()));
    let words = RichText::new(status(run, on)).small().color(color);
    // With room for "Copied." from the start: the words would break anew at
    // the click that brings it.
    let buttons: f32 = [COPIED, "Copy output", "Hide output"]
        .map(|text| gap + widgets::text_width(ui, text))
        .iter()
        .sum();
    let line = match run.at {
        // A chain's words change with each step, and would move them too.
        Some(_) => BESIDE,
        None => widgets::text_width(ui, words.clone()).min(BESIDE),
    };
    let beside = line + buttons <= ui.available_width();
    let copied_now = *last == Some(run.id);
    let said = |ui: &mut Ui| {
        let said = ui.label(words);
        if run.status == RunStatus::Running {
            tick(ui, &said, &run.clock);
        }
    };
    let does = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = gap;
        // On the side where it moves nothing: the row ends at the right.
        if copied_now && beside {
            say_copied(ui);
        }
        if !run.lines.is_empty() {
            let copy = widgets::quiet(ui, "Copy output", None);
            if said::named(copy, &format!("Copy output of {label}")).clicked() {
                ui.ctx()
                    .copy_text(copied(run.lines.iter().map(Arc::as_ref)));
                *last = Some(run.id);
            }
        }
        let hide = run.status != RunStatus::Running && toggle(ui, label, true);
        if copied_now && !beside {
            say_copied(ui);
        }
        hide
    };
    if beside {
        let row = rows::Ends::new(ui, ("output", panel)).wrap().spacing(gap);
        return row.show(ui, said, does).1;
    }
    said(ui);
    ui.horizontal_wrapped(does).inner
}

/// Tells that an output is on the clipboard, which nothing else shows.
pub(super) fn say_copied(ui: &mut Ui) {
    let r = widgets::small_muted(ui, COPIED);
    said::polite(ui, &r);
}

/// What a command printed, called `name`: in a part of the window `tall`
/// points high at most, which stays at the end of it as more comes.
pub(super) fn lines<'a>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    name: &str,
    tall: f32,
    printed: impl Iterator<Item = &'a OutputLine>,
) {
    let pal = Palette::of(ui.ctx());
    let area = ScrollArea::vertical()
        .max_height(tall)
        // In a sheet too, which gives its content no more room than it had.
        .min_scrolled_height(tall)
        .stick_to_bottom(true)
        .auto_shrink([false, true]);
    // Its sheet may have closed with the output scrolled back.
    let opens = super::sheets::opens(ui.ctx());
    super::scroll::text(ui, salt, name, area, |ui| {
        if opens {
            super::scroll::to_end(ui);
        }
        for line in printed {
            let color = if line.stderr { pal.changed } else { pal.ink };
            // A gutter on every line, where a bar marks what the command
            // wrote as an error: its colour alone was all that told it.
            Frame::new().inner_margin(GUTTER).show(ui, |ui| {
                let r = ui.label(mono(&line.text).color(color));
                if line.stderr {
                    super::marks::error_line(ui, r.rect);
                    said::label(&r, &format!("Error output: {}", line.text));
                }
            });
        }
    });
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

/// What the clipboard gets of it: the text of both outputs, as it came.
pub(super) fn copied<'a>(printed: impl Iterator<Item = &'a OutputLine>) -> String {
    let texts: Vec<&str> = printed.map(|line| line.text.as_str()).collect();
    texts.join("\n")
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
            run.push(crate::core::OutputLine::new(stderr, text));
        }
        let printed = run.lines.iter().map(Arc::as_ref);
        assert_eq!(copied(printed), "one\nerror\n\nthree");
    }
}
