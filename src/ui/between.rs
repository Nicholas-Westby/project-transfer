//! Which computers a built-in command goes between, where the window shows
//! it: on a line under its row, and after its name in a short list. The
//! words are `remote_commands::Between`'s.

use super::continuous_about;
use super::theme::Palette;
use crate::core::{PeerView, UiState};
use crate::model::{Command, InstanceId, ProjectId, groups::Row};
use crate::protocol::RemoteCommand;
use crate::remote_commands::{self, Between, Continuous, builtin, gated, may_anyway};
use egui::text::LayoutJob;
use egui::{Label, RichText, TextFormat, TextStyle, Ui};

/// For one this computer keeps, with every computer ticked for it.
pub(super) fn here(s: &UiState, c: &Command) -> Option<String> {
    if let Some(set) = Continuous::of(c) {
        let ends = continuous_about::ends(s, set);
        return Some(ends.unwrap_or_else(|| "No computer chosen yet".into()));
    }
    let between = Between::of(builtin(c)?, true)?;
    Some(between.for_ticked(&ticked(s, c), &waits(s, c)))
}

/// The names of the computers ticked for `c`.
pub(super) fn ticked(s: &UiState, c: &Command) -> Vec<String> {
    ticked_peers(s, c).map(|p| p.peer.name.clone()).collect()
}

fn ticked_peers<'a>(s: &'a UiState, c: &'a Command) -> impl Iterator<Item = &'a PeerView> {
    let all = c.remote.iter().flat_map(|r| &r.computers);
    all.filter_map(|id| s.peer(*id))
}

/// The names of those among them whose requests by `c` wait for this
/// computer's user.
pub(super) fn waits(s: &UiState, c: &Command) -> Vec<String> {
    if !gated(c) {
        return vec![];
    }
    let kind = builtin(c).unwrap_or_default();
    let wait = ticked_peers(s, c).filter(|p| !may_anyway(p.peer.allows, kind));
    wait.map(|p| p.peer.name.clone()).collect()
}

/// Which of the computers `ids` need no approval for the built-in command
/// `kind`, under a tick that asks for it, and how to change that.
pub(super) fn unasked(ui: &mut Ui, s: &UiState, ids: &[InstanceId], kind: &str) {
    let peers = ids.iter().filter_map(|id| s.peer(*id));
    let those = peers.filter(|p| may_anyway(p.peer.allows, kind));
    let names: Vec<String> = those.map(|p| p.peer.name.clone()).collect();
    if !names.is_empty() {
        let anyway = remote_commands::anyway(&names, kind);
        let how = "Turn that off under Manage paired computers.";
        super::widgets::caution(ui, &format!("{anyway}. {how}"));
    }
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
        Row::There(peer, id) => there(s.peer(peer)?, s.remote_command((peer, project, id))?),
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
