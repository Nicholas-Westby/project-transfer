//! Projects the selected computer has and this one doesn't, under the local
//! ones in the project list, each pullable into a new local project.

use super::list_width::INDENT;
use super::said;
use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use super::{App, focus, rows};
use crate::core::{Action, TransferState, UiState};
use crate::model::{Direction, ProjectId};
use crate::transfer::TransferRequest;
use egui::{FontId, RichText, Sense, Ui};

/// The selected peer's projects that are not here, sorted by name.
pub fn remote_only(s: &UiState) -> Vec<(ProjectId, String)> {
    let mut list: Vec<(ProjectId, String)> = s
        .remote_projects
        .iter()
        .filter(|(id, _)| s.project(**id).is_none())
        .map(|(id, p)| (*id, p.name.clone()))
        .collect();
    list.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then(a.0.cmp(&b.0))
    });
    list
}

/// The projects only on the selected computer, while the list shows them:
/// while that computer is online. Offline, its list is from its last
/// answer and may be stale.
pub fn showing(s: &UiState) -> Vec<(ProjectId, String)> {
    let peer = s.selected_peer.and_then(|id| s.peer(id));
    match peer {
        Some(p) if p.online => remote_only(s),
        _ => Vec::new(),
    }
}

/// Why pulling `project`, which is not here, can't start, or None when it
/// can.
pub fn pull_blocked(s: &UiState, project: ProjectId) -> Option<String> {
    let peer = s.selected_peer.and_then(|id| s.peer(id))?;
    let name = &peer.peer.name;
    // Pull files stands in for leave to pull, for that project alone.
    if !peer.peer.granted.may_pull_from_me && !super::pull_offer::for_theirs(s, project) {
        return Some(format!(
            "{name} doesn't allow pulls to this computer. Allow it on {name}."
        ));
    }
    if !matches!(s.transfer, TransferState::Idle) {
        return Some("Another transfer is open. Finish it first.".into());
    }
    None
}

impl App {
    /// `listed` is every project the list shows, for a Shift-click's range.
    pub(super) fn remote_projects(&mut self, ui: &mut Ui, s: &UiState, listed: &[ProjectId]) {
        let list = showing(s);
        let peer = s.selected_peer.and_then(|id| s.peer(id));
        let Some(peer) = peer.filter(|_| !list.is_empty()) else {
            return;
        };
        let pal = Palette::of(ui.ctx());
        let reasons: Vec<Option<String>> =
            list.iter().map(|(id, _)| pull_blocked(s, *id)).collect();
        // Said once over the list when it stops them all.
        let all = reasons.iter().all(|r| r.is_some() && *r == reasons[0]);
        let blocked = reasons[0].clone().filter(|_| all);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(INDENT);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Only on {}", peer.peer.name))
                        .font(FontId::new(15.0, semibold()))
                        .color(pal.muted()),
                )
                .wrap(),
            );
        });
        let selecting = self.view.selection.is_some();
        if let Some(why) = blocked.as_ref().filter(|_| !selecting) {
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                ui.add(egui::Label::new(RichText::new(why).small().color(pal.muted())).wrap());
            });
        }
        ui.add_space(4.0);
        let (mut pull, mut tick) = (None, None);
        for ((id, name), reason) in list.iter().zip(&reasons) {
            if selecting {
                self.tick_row(ui, *id, name, None, listed);
                continue;
            }
            // Known by its project, not by how many rows are over it.
            focus::keep(ui, ("only there", *id), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(INDENT);
                    let name_first = |ui: &mut Ui| {
                        let text = RichText::new(name).color(pal.muted());
                        // Not a stop for the keyboard: only a modified click
                        // does anything, and Pull is beside it.
                        let label = egui::Label::new(text).truncate().sense(Sense::CLICK);
                        // Only on the other computer, there is no project to
                        // show; a click can only start ticking, as on one here.
                        let m = ui.input(|i| i.modifiers);
                        ui.add(label).clicked() && (m.command || m.shift)
                    };
                    let then_pull = |ui: &mut Ui| {
                        let button = ui.add_enabled(reason.is_none(), egui::Button::new("Pull"));
                        let button = said::named(button, &format!("Pull {name}"));
                        let button = match reason {
                            Some(why) if !all => button.off(why),
                            _ => button,
                        };
                        button.clicked()
                    };
                    let row = rows::Ends::new(ui, ("remote project", *id));
                    let (ticked, pulled) = row.show(ui, name_first, then_pull);
                    if ticked {
                        tick = Some(*id);
                    }
                    if pulled {
                        pull = Some(*id);
                    }
                });
                // A preview can save a project rule even when the first pull
                // is cancelled. Keep those rules reachable before adoption.
                if s.me.project_ignores.contains_key(id) {
                    ui.horizontal(|ui| {
                        ui.add_space(INDENT);
                        self.project_ignores_button(ui, s, *id);
                    });
                }
            });
        }
        if let Some(id) = tick {
            self.clicked(ui, id, listed);
        }
        if let Some(project) = pull {
            // Selected once the pull has created it here.
            self.view.select_when_added = Some(project);
            let req = TransferRequest {
                peer: peer.peer.id,
                project,
                direction: Direction::Pull,
                send_everything: false,
                only_chosen: false,
            };
            self.view.last_request = Some(req.clone());
            self.act(Action::Prepare(req));
        }
    }
}
