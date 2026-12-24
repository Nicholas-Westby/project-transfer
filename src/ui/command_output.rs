//! What a command printed and how its run stands, under the command's row:
//! one run here, for this computer's user or for another computer, or one
//! on another computer.

use super::output_reveal::Panel;
use super::run_status::{color, status, status_untimed, tick};
use super::theme::{self, Palette};
use super::widgets::{self, mono};
use super::{focus, links, output_keyboard, rows, said};
use crate::core::{CommandRun, OutputLine, RunStatus};
use egui::{Frame, Id, Margin, Response, RichText, ScrollArea, Ui};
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
    let ids = ui.scope_id().with("output");
    if view.hidden_output.contains(&run.id) {
        let row = ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = links::gap(ui);
            let (show, pressed) = toggle(ui, ids, label, false);
            if pressed {
                view.hidden_output.remove(&run.id);
            }
            if run.status == RunStatus::Running {
                let said = widgets::small_muted(ui, status(run, on));
                tick(ui, &said, &run.clock);
            }
            show
        });
        view.hand_on(ui, panel, (row.response.rect, true), |_| row.inner);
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
                let replies = run.input.as_ref().map(|input| {
                    let reply = view.replies.entry(input.id).or_default();
                    reply.field(ui, input, label, ids.with("replies"))
                });
                let last = &mut view.copied_output;
                let (stands, hide) = foot(ui, last, (ids, panel), label, run, on);
                (replies.unwrap_or(stands), hide)
            };
            Frame::new().inner_margin(GUTTER).show(ui, under).inner
        });
    let at = output.response.rect;
    view.reveal_panel(ui, panel, run, at);
    let (words, hide) = output.inner;
    view.hand_on(ui, panel, (at, false), |hidden| match hide {
        Some((hide, _)) if hidden => hide,
        _ => words,
    });
    if hide.is_some_and(|(_, pressed)| pressed) {
        view.hidden_output.insert(run.id);
    }
}

/// The line under an output: how the run stands, and what can be done with
/// the output beside that or, where there is no room, under it. `last` is
/// the run whose output was copied last. Returns the words on the run and,
/// where it can be hidden, the button for that and whether it was pressed.
fn foot(
    ui: &mut Ui,
    last: &mut Option<uuid::Uuid>,
    (ids, panel): (Id, Panel),
    label: &str,
    run: &CommandRun,
    on: Option<&str>,
) -> (Id, Option<(Id, bool)>) {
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
        let r = output_keyboard::words(ui, ids.with("status"), words);
        if run.status == RunStatus::Running {
            if r.has_focus() {
                said::label(&r, &status_untimed(run, on));
            }
            tick(ui, &r, &run.clock);
        }
        r.id
    };
    let does = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = gap;
        // On the side where it moves nothing: the row ends at the right.
        if copied_now && beside {
            say_copied(ui);
        }
        if !run.lines.is_empty() && button(ui, ids, "Copy output", label).clicked() {
            ui.ctx()
                .copy_text(copied(run.lines.iter().map(Arc::as_ref)));
            *last = Some(run.id);
        }
        let hide = (run.status != RunStatus::Running).then(|| toggle(ui, ids, label, true));
        if copied_now && !beside {
            say_copied(ui);
        }
        hide
    };
    if beside {
        let row = rows::Ends::new(ui, ("output", panel)).wrap().spacing(gap);
        return row.show(ui, said, does);
    }
    (said(ui), ui.horizontal_wrapped(does).inner)
}

/// A text button of the panel, whose ids start with `ids`: what comes and
/// goes beside or above it, such as "Copied.", leaves the keyboard on it.
fn button(ui: &mut Ui, ids: Id, does: &'static str, label: &str) -> Response {
    let add = |ui: &mut Ui| {
        let r = widgets::quiet(ui, does, None);
        said::named(r, &format!("{does} of {label}"))
    };
    // A part of a line that wraps doesn't go on to the next one by itself.
    rows::room_for(ui, widgets::text_width(ui, does));
    focus::keep_as(ui, ids.with(does), add)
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

/// The button that hides an `open` output or shows a hidden one, and
/// whether it was pressed.
fn toggle(ui: &mut Ui, ids: Id, label: &str, open: bool) -> (Id, bool) {
    let r = button(
        ui,
        ids,
        if open { "Hide output" } else { "Show output" },
        label,
    );
    said::expanded(&r, open);
    let asked = said::expansion(ui.ctx(), r.id);
    (r.id, asked.map_or_else(|| r.clicked(), |want| want != open))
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
