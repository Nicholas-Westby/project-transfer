//! The main panel while projects are ticked in the list: which ones, where
//! each is, and Pull, Sync and Push for all of them at once.

use super::selection::{for_kind, kind_words, name_of};
use super::theme::{Palette, title_style};
use super::transfer_bar::{KINDS, sync_transfer_blocked, transfer_buttons};
use super::widgets;
use super::{App, Sheet, focus, links, menu, pull_offer, rows};
use crate::core::{Action, Batch, TransferState, UiState};
use crate::model::{Direction, ProjectId, TransferKind};
use crate::transfer::BatchRequest;
use egui::{Grid, Id, Key, RichText, Ui};

/// Where the id of the button that moves projects is kept.
const MOVE: &str = "move ticked projects";

impl App {
    pub(super) fn batch_panel(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        self.escape(ui, s);
        let listed = self.listed(s, &self.parts(s));
        let chosen = match &self.view.selection {
            Some(sel) => sel.in_order(&listed),
            None => return,
        };
        let peer = super::peer_name(s);
        let named = peer.clone().unwrap_or_else(|| "the other computer".into());
        self.batch_title(ui, &listed, chosen.len());
        ui.add_space(6.0);
        widgets::muted(
            ui,
            match chosen.len() {
                0 => {
                    "Tick projects in the list to push, pull or sync them together, or to move \
                     them to another group. Shift-click ticks every project between two."
                }
                _ => {
                    "Each is compared first. One preview shows them all before anything is written."
                }
            },
        );
        if !chosen.is_empty() {
            ui.add_space(12.0);
            Grid::new("ticked_projects")
                .num_columns(2)
                .spacing([24.0, 8.0])
                .show(ui, |ui| {
                    for &id in &chosen {
                        ui.label(RichText::new(name_of(s, id)).color(pal.ink));
                        widgets::muted(ui, whereabouts(s, id, peer.as_deref()));
                        ui.end_row();
                    }
                });
        }
        ui.add_space(16.0);
        let words = KINDS.map(|k| {
            let (blocked, note) = kind_words(s, &chosen, k, &named);
            (peer_reason(s, &chosen, k).or(blocked), note)
        });
        // One part, beside each other or stacked: what follows keeps the
        // keyboard.
        let start = |ui: &mut Ui| transfer_buttons(ui, &named, &words);
        if let Some(kind) = focus::keep(ui, "buttons", start) {
            self.start_batch(s, kind, for_kind(s, &chosen, kind).0);
        }
        ui.add_space(6.0);
        self.send_everything_row(ui, false);
        if !chosen.is_empty() {
            ui.add_space(10.0);
            self.move_button(ui, s, chosen);
        }
    }

    /// What moves the ticked projects to another group of the list. A menu of
    /// their rows does the same; this one is in sight.
    fn move_button(&mut self, ui: &mut Ui, s: &UiState, chosen: Vec<ProjectId>) {
        let shown = self.shown(s);
        // One that is only on the other computer is in no group here.
        let here = |id: &ProjectId| shown.iter().any(|p| p.id == *id);
        let mine: Vec<ProjectId> = chosen.into_iter().filter(here).collect();
        if mine.is_empty() {
            return;
        }
        let label = "Move to group";
        let r = widgets::dropdown(ui, RichText::new(label), true);
        let mut to = None;
        ui.data_mut(|d| d.insert_temp(Id::unique(MOVE), r.id));
        menu::under(&r, label).show(|ui| to = self.move_items(ui, s, &mine));
        if let Some(to) = to {
            self.send_to(s, mine, to, false);
        }
    }

    /// "3 projects selected", and ways to tick all of them or none.
    fn batch_title(&mut self, ui: &mut Ui, listed: &[ProjectId], ticked: usize) {
        let pal = Palette::of(ui.ctx());
        let title = match ticked {
            0 => "No projects selected".to_string(),
            1 => "1 project selected".to_string(),
            n => format!("{n} projects selected"),
        };
        let sides = rows::Ends::new(ui, "batch title")
            .height(ui.text_style_height(&title_style()))
            .spacing(links::gap(ui))
            .truncate();
        let (_, (all, none)) = sides.show(
            ui,
            |ui| {
                ui.label(
                    RichText::new(title)
                        .text_style(title_style())
                        .color(pal.ink),
                );
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = links::gap(ui);
                let mut links = rows::Links::new(ui);
                let some_left = ticked < listed.len();
                let (all, none) = ("Select all", "Clear selection");
                let all = links.link(some_left, all, all, Some(pal.route));
                let none = links.link(ticked > 0, none, none, None);
                if let Some(all) = &all {
                    links.or(all.id);
                    // The projects moved out of sight took the button that
                    // moved them along, with the keyboard on it.
                    let gone = ui.data(|d| d.get_temp::<Id>(Id::unique(MOVE)));
                    if ticked == 0 && gone.is_some_and(|id| ui.memory(|m| m.has_focus(id))) {
                        all.request_focus();
                    }
                }
                [all, none].map(|r| r.is_some_and(|r| r.clicked())).into()
            },
        );
        if let Some(sel) = &mut self.view.selection {
            if all {
                sel.ticked.extend(listed);
            }
            if none {
                sel.ticked.clear();
            }
        }
    }

    /// Escape stops selecting, unless it closes something over the window
    /// or ends an edit.
    fn escape(&mut self, ui: &Ui, s: &UiState) {
        let busy = self.view.sheet != Sheet::None
            || self.view.confirm.is_some()
            || !matches!(s.transfer, TransferState::Idle)
            || self.pair_asks(s).is_some()
            || s.pairing.is_some()
            || egui::Popup::is_any_open(ui.ctx())
            || ui.memory(|m| m.focused().is_some());
        if !busy && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.view.selection = None;
        }
    }

    /// Keeps the selection on the projects of a batch that took on the
    /// other computer's ids as they ran.
    pub(super) fn follow_batch(&mut self, s: &UiState) {
        let mut moved = Vec::new();
        for &(from, to) in &self.view.batch_follow {
            if s.project(from).is_some() || s.project(to).is_none() {
                continue;
            }
            if self.view.selected == Some(from) {
                self.view.selected = Some(to);
            }
            moved.push((from, to));
            if let Some(sel) = &mut self.view.selection
                && sel.ticked.remove(&from)
            {
                sel.ticked.insert(to);
            }
        }
        for (from, to) in moved {
            self.follow_groups(s, from, to);
        }
    }

    fn start_batch(&mut self, s: &UiState, kind: TransferKind, projects: Vec<ProjectId>) {
        let Some(peer) = s.selected_peer else {
            return;
        };
        self.act(Action::PrepareBatch(BatchRequest {
            peer,
            kind,
            projects,
            send_everything: self.view.send_everything,
        }));
        self.view.send_everything = false;
        // It is for one project, and not kept for a later one either.
        self.view.only_chosen = false;
    }
}

/// (old id, new id) for each project of `b` that takes on the other
/// computer's id when it runs.
pub(super) fn links(b: &Batch) -> Vec<(ProjectId, ProjectId)> {
    b.items
        .iter()
        .filter_map(|i| i.preview.as_ref()?.link.as_ref())
        .map(|l| (l.from, l.to))
        .collect()
}

/// Why the selected computer stands in the way of the button for `kind`,
/// with `chosen` ticked.
fn peer_reason(s: &UiState, chosen: &[ProjectId], kind: TransferKind) -> Option<String> {
    match kind {
        TransferKind::Push => {
            let (ids, _) = for_kind(s, chosen, kind);
            let all = !ids.is_empty() && ids.iter().all(|id| pull_offer::may_push(s, *id));
            super::transfer_bar::peer_stops(s, Direction::Push, "", all)
        }
        TransferKind::Pull => pull_offer::several_blocked(s, &for_kind(s, chosen, kind).0),
        TransferKind::Sync => sync_transfer_blocked(s),
    }
}

/// Where a ticked project is, which says what each button can do with it.
fn whereabouts(s: &UiState, id: ProjectId, peer: Option<&str>) -> String {
    let here = s
        .project(id)
        .is_some_and(|p| p.folders.iter().any(|f| f.local_path.is_some()));
    let there = s.remote_projects.contains_key(&id);
    match (here, there, peer) {
        (true, true, Some(peer)) => format!("Here and on {peer}"),
        (true, false, Some(_)) => "Only here".into(),
        (true, _, None) => "Here".into(),
        (false, true, Some(peer)) => format!("Only on {peer}"),
        _ => "No folder on this computer yet".into(),
    }
}
