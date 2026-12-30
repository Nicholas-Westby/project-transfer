//! How the last run of a command went, or that one goes on, in the row of
//! the command: in a few words, which show and hide what it printed, and
//! with Stop beside them while there is something to stop. They have the
//! same room for every run, whatever they say, and before the first one.
//! Other computers and programs can start runs one right after the other,
//! and nothing in the list moves with them.

use super::output_reveal::Panel;
use super::outputs::Outputs;
use super::rows::Links;
use super::run_status::{brief, color, status};
use super::theme::Palette;
use super::tips::Tips as _;
use super::{focus, links, said, widgets};
use crate::core::{CommandRun, RunStatus};
use egui::{Atom, Button, IdSalt, RichText, Ui, vec2};

/// The most room it takes, which "Running for Laptop Quiet Finch…" and Stop
/// fit in: longer words are cut, and whole in their tip.
pub(super) const WIDE: f32 = 264.0;

/// The most of its row that it takes, unless that is too little for the
/// mark, "Running…" and Stop.
const SHARE: f32 = 1.0 / 3.0;
const LEAST: f32 = 132.0;

/// The size of the mark that says whether the output shows.
const MARK: f32 = 8.0;

/// The run that a row tells of.
#[derive(Clone, Copy)]
pub(super) struct Last<'a> {
    pub run: Option<&'a CommandRun>,
    /// The computer it runs on when that isn't this one.
    pub on: Option<&'a str>,
    pub panel: Panel,
}

impl Last<'_> {
    pub fn running(&self) -> bool {
        self.run.is_some_and(|r| r.status == RunStatus::Running)
    }
}

/// How wide it is in a row as wide as `ui`.
pub(super) fn width(ui: &Ui) -> f32 {
    let row = ui.available_width();
    (row * SHARE).round().clamp(LEAST, WIDE).min(row)
}

/// Draws it as the first of the `links` of the command that `label` names,
/// `wide` points of them, or on a line of its own where they take several.
/// Returns whether Stop was pressed.
pub(super) fn draw(
    links: &mut Links<'_>,
    outputs: &mut Outputs,
    last: Last<'_>,
    label: &str,
    wide: f32,
) -> bool {
    let mut words = links.words(wide, last.run.is_some());
    let running = last.running();
    let pal = Palette::of(links.ui.ctx());
    if let Some(run) = last.run {
        let ui = &mut *links.ui;
        if running {
            words -= ui.spacing().item_spacing.x + widgets::text_width(ui, "Stop");
        }
        said_and_shown(ui, outputs, last, run, label, words);
    }
    let stop = links.pressed(running, "Stop", label, Some(pal.removed));
    links.others();
    stop
}

/// The words, which show what the run printed and put it away. However few
/// they are, they have all of their room, which is `wide`.
fn said_and_shown(
    ui: &mut Ui,
    outputs: &mut Outputs,
    last: Last<'_>,
    run: &CommandRun,
    label: &str,
    wide: f32,
) {
    let pal = Palette::of(ui.ctx());
    let shown = outputs.shows(last.panel, run);
    let words = brief(run, last.on.is_some());
    let mark = IdSalt::new("shown or away");
    let r = focus::keep(ui, ("run words", last.panel), |ui| {
        ui.set_width(wide);
        ui.spacing_mut().icon_spacing = 6.0;
        let text = RichText::new(&words).small().color(color(run, pal));
        let button = Button::new((Atom::custom(mark, vec2(MARK, MARK)), text));
        links::frameless(ui, button.truncate())
    });
    let at = r.rect.left_center() + vec2(MARK / 2.0, 0.0);
    widgets::chevron(ui, at, shown, pal.muted());
    let r = said::named(r, &format!("{} Output of {label}", sentence(&words)));
    said::expanded(&r, shown);
    if outputs.keyboard_comes(last.panel) {
        r.request_focus();
    }
    let asked = said::expansion(ui.ctx(), r.id);
    let r = r.tip(format!(
        "{} Choose it to {} what it printed.",
        sentence(&status(run, last.on)),
        if shown { "hide" } else { "see" }
    ));
    if asked.map_or_else(|| r.clicked(), |want| want != shown) {
        outputs.show(last.panel, !shown);
    }
}

fn sentence(words: &str) -> String {
    match words.ends_with(['.', '…', '!', '?']) {
        true => words.into(),
        false => format!("{words}."),
    }
}
