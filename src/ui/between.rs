//! Which computers a built-in command goes between, where the window shows
//! it: on a line under its row, and after its name in a short list. The
//! words are `remote_commands::Between`'s.

use super::theme::Palette;
use crate::core::{PeerView, UiState};
use crate::model::{Command, ProjectId, groups::Row};
use crate::protocol::RemoteCommand;
use crate::remote_commands::{Between, builtin, gated};
use egui::text::LayoutJob;
use egui::{Label, RichText, TextFormat, TextStyle, Ui};

/// For one this computer keeps, with every computer ticked for it.
pub(super) fn here(s: &UiState, c: &Command) -> Option<String> {
    let between = Between::of(builtin(c)?, true)?;
    Some(between.for_ticked(&ticked(s, c), gated(c)))
}

/// The names of the computers ticked for `c`.
pub(super) fn ticked(s: &UiState, c: &Command) -> Vec<String> {
    let all = c.remote.iter().flat_map(|r| &r.computers);
    let known = all.filter_map(|id| s.peer(*id));
    known.map(|v| v.peer.name.clone()).collect()
}

/// For one that `peer` keeps for this computer.
pub(super) fn there(peer: &PeerView, c: &RemoteCommand) -> Option<String> {
    let between = Between::of(c.builtin.as_deref()?, false)?;
    Some(between.said(&peer.peer.name))
}

/// For the command of `row`, by which the run history knows it.
pub(super) fn of_row(s: &UiState, project: ProjectId, row: Row) -> Option<String> {
    match row {
        Row::Here(id) => {
            let mut all = s.project(project)?.commands.iter();
            here(s, all.find(|c| c.id == id)?)
        }
        Row::There(peer, id) => {
            let mut all = s.remote_commands.get(&peer)?.iter();
            there(s.peer(peer)?, all.find(|c| c.id == id)?)
        }
    }
}

/// `name`, then in quieter ink what tells it from others of that name.
pub(super) fn after(ui: &Ui, style: TextStyle, name: &str, words: Option<&str>) -> LayoutJob {
    let pal = Palette::of(ui.ctx());
    let format = |ink| TextFormat::simple(style.resolve(ui.style()), ink);
    let mut text = LayoutJob::default();
    text.append(name, 0.0, format(pal.ink));
    if let Some(words) = words {
        text.append(&format!(" · {words}"), 0.0, format(pal.muted()));
    }
    text
}

/// `words` on a line of their own, and on further ones in a narrow window:
/// cut short, they would lose the computer they end with.
pub(super) fn line(ui: &mut Ui, words: &str) {
    let text = RichText::new(words).color(Palette::of(ui.ctx()).muted());
    ui.add(Label::new(text).wrap());
}
