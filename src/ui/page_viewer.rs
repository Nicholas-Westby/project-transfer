//! The viewer over a project's page: a file that the last check found, as
//! each computer has it, with the others of its card beside it.

use super::App;
use super::card_parts::key;
use super::file_foot::Asks;
use super::file_steps::Steps;
use super::file_view::{self, Over};
use super::preview::Tick;
use crate::core::{Action, UiState};
use crate::model::Project;
use crate::transfer::check::Side;
use crate::transfer::listed::{Listed, Listing};
use crate::viewer::{Copies, FileAsk, FileView, Opener};
use egui::Ui;

/// Whether `l`, which `by` changed or both computers did, stands for one file
/// of `p` that can be shown, and not for all that is in a repository.
pub(super) fn shows(p: &Project, l: &Listed, by: Option<Side>) -> bool {
    let one = l.rel != ".git" && !l.rel.ends_with("/.git");
    let mut folders = p.folders.iter();
    let placed = folders.any(|f| f.id == l.folder && f.local_path.is_some());
    // A folder that only the other computer has needs no place here.
    one && (placed || !Copies::after(l.edit, by).here())
}

/// What opens the file of a line, which `by` changed or both computers did:
/// both copies, or the one there is.
pub(super) fn words(l: &Listed, by: Option<Side>) -> &'static str {
    match Copies::after(l.edit, by) {
        Copies::Both => "Diff",
        _ => "View",
    }
}

/// The files of the card for what `by` changed in `p`, or both did.
fn card<'a>(p: &Project, list: &'a Listing, by: Option<Side>) -> Vec<&'a Listed> {
    let files: Vec<&Listed> = match by {
        Some(Side::Here) => list.here.iter().collect(),
        Some(Side::There) => list.there.iter().collect(),
        None => list.both.iter().map(|(l, _)| l).collect(),
    };
    files.into_iter().filter(|l| shows(p, l, by)).collect()
}

/// Whether the viewer is over a project's page.
pub(super) fn open(s: &UiState) -> Option<(&FileView, Option<Side>)> {
    let view = s.file_view.as_ref()?;
    match view.ask.opener {
        Opener::Page(by) => Some((view, by)),
        Opener::Preview(_) => None,
    }
}

impl App {
    /// Opens the file of the line `l` on the page of `p`.
    pub(super) fn open_listed(&self, s: &UiState, p: &Project, l: &Listed, by: Option<Side>) {
        let ask = s
            .selected_peer
            .and_then(|peer| FileAsk::listed(p, peer, l, by));
        if let Some(ask) = ask {
            self.act(Action::OpenFile(ask));
        }
    }

    pub(super) fn page_viewer(&mut self, ui: &mut Ui, s: &UiState) {
        let Some((view, by)) = open(s) else {
            return;
        };
        let ask = &view.ask;
        // Unpaired meanwhile, or the project was removed.
        let (Some(peer), Some(p)) = (s.peer(ask.peer), s.project(ask.project)) else {
            self.act(Action::CloseFile);
            return;
        };
        let list = self.view.cards.of(p.id, ask.peer);
        let files = card(p, &list, by);
        let place = |folder| list.folders.iter().position(|(id, _)| *id == folder);
        let at = (place(ask.folder), ask.rel.as_str());
        let steps = Steps::among(
            &files,
            |l| (place(l.folder), l.rel.as_str()).cmp(&at),
            |l| FileAsk::listed(p, ask.peer, l, by),
        );
        let its = files
            .iter()
            .find(|l| l.folder == ask.folder && l.rel == ask.rel);
        let its = its.map(|l| key(l)).filter(|_| by.is_some());
        let off = |k| self.view.cards.unticked.contains(k);
        let over = Over {
            peer: &peer.peer.name,
            folder: list.place(ask.folder),
            tick: its
                .as_ref()
                .map(|k| if off(k) { Tick::Off } else { Tick::On }),
            wrap: !s.me.unwrapped,
            steps,
            still: self.view.viewed.follow(ui.ctx(), Some(view)),
        };
        match (file_view::sheet(ui, view, &over), its) {
            (Some(Asks::Include(true)), Some(k)) => _ = self.view.cards.unticked.remove(&k),
            (Some(Asks::Include(false)), Some(k)) => _ = self.view.cards.unticked.insert(k),
            (Some(asks), _) => self.act(asks.action(ask)),
            (None, _) => {}
        }
    }
}
