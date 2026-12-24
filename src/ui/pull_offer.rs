//! Built-in transfers on the computer granted access. Both the offered
//! command and the matching project button open a transfer preview.

use super::pull_files::NEWER;
use super::remote_rows::{for_project, offered, row_of};
use super::said;
use super::selection::name_of;
use super::tips::Tips as _;
use super::transfer_bar::peer_stops;
use super::widgets;
use super::{App, Sheet, between, rows};
use crate::core::{PeerView, TransferState, UiState, name_list};
use crate::model::{Direction, InstanceId, ProjectId, TransferKind};
use crate::protocol::RemoteCommand;
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use egui::{Button, Ui};

fn pulls(c: &RemoteCommand) -> bool {
    c.builtin.as_deref() == Some(PULL_FILES)
}

/// Whether the selected computer lets this one pull the files of the
/// project `id` here, whatever it allows otherwise.
pub(super) fn for_local(s: &UiState, id: ProjectId) -> bool {
    for_project(s, id).is_some_and(|(_, list)| list.into_iter().any(pulls))
}

pub(super) fn may_push(s: &UiState, id: ProjectId) -> bool {
    for_project(s, id).is_some_and(|(_, list)| {
        list.iter()
            .any(|c| c.builtin.as_deref() == Some(PUSH_FILES))
    })
}

/// The same for `theirs`, a project of that computer's that isn't here.
pub(super) fn for_theirs(s: &UiState, theirs: ProjectId) -> bool {
    offered(s).is_some_and(|(_, all)| all.iter().any(|c| c.project == theirs && pulls(c)))
}

/// Why the projects `ids` can't be pulled together right now, if they
/// can't. Pull files stands in for leave to pull when each of them has it.
pub(super) fn several_blocked(s: &UiState, ids: &[ProjectId]) -> Option<String> {
    let has = |id: &&ProjectId| for_local(s, **id) || for_theirs(s, **id);
    let with: Vec<&ProjectId> = ids.iter().filter(has).collect();
    let all = !ids.is_empty() && with.len() == ids.len();
    let why = peer_stops(s, Direction::Pull, "", all)?;
    // Only the missing leave stands in the way, and some of them have it.
    let name = super::peer_name(s).filter(|_| peer_stops(s, Direction::Pull, "", true).is_none());
    match (name, with.is_empty()) {
        (Some(name), false) => {
            let names: Vec<String> = with.iter().map(|id| name_of(s, **id)).collect();
            Some(format!(
                "{name} lets this computer pull only {}. Untick the others, or allow pulls on \
                 {name}.",
                name_list(&names)
            ))
        }
        _ => Some(why),
    }
}

/// What the scan of `project` may wait for, for the sheet that says it is
/// under way: someone on the other computer approves each transfer that
/// goes by a grant which asks first. Nothing else here would say so. A
/// sync goes by none: it needs leave to push and to pull.
pub(super) fn asks_first(
    s: &UiState,
    peer: InstanceId,
    project: ProjectId,
    direction: Direction,
) -> &'static str {
    let Some((there, all)) = s.peer(peer).zip(s.remote_commands.get(&peer)) else {
        return "";
    };
    let offers = match s.project(project) {
        Some(p) => s.for_project(p, all),
        None => all.iter().filter(|c| c.project == project).collect(),
    };
    let may = there.peer.granted;
    let (may, builtin) = match direction {
        Direction::Pull => (may.may_pull_from_me, PULL_FILES),
        Direction::Push => (may.may_push_to_me, PUSH_FILES),
    };
    let by = |c: &&RemoteCommand| c.gated && c.builtin.as_deref() == Some(builtin);
    // A computer that may do the same anyway doesn't go by the grant.
    match !may && offers.iter().any(by) {
        true => " Someone there has to approve it first.",
        false => "",
    }
}

/// The project here that the offer `c` belongs to, as its row is filed;
/// the other computer's own when it is new here, which a pull makes one of.
fn here_for(s: &UiState, c: &RemoteCommand) -> ProjectId {
    if s.project(c.project).is_some() {
        return c.project;
    }
    let files_it = |id: ProjectId| {
        let (_, list) = for_project(s, id)?;
        list.into_iter()
            .any(|o| (o.project, o.id) == (c.project, c.id))
            .then_some(id)
    };
    let here = s.projects.iter().find_map(|p| files_it(p.id));
    here.unwrap_or(c.project)
}

/// In the sheets of a pull or push nobody here started: who did, and
/// that no line of it waits for a tick. `above` and `below` set it apart
/// from its neighbours.
pub(super) fn by_program(ui: &mut Ui, s: &UiState, above: f32, below: f32) {
    let Some(req) = &s.by_program else {
        return;
    };
    let text = match req.direction {
        Direction::Pull => "A program on this computer asked for this pull, through the control \
                            API. It pulls everything: what only this computer has is replaced \
                            or removed too."
            .to_string(),
        Direction::Push => {
            let name = s
                .peer(req.peer)
                .map_or("the other computer", |p| &p.peer.name);
            format!(
                "A program on this computer asked for this push, through the control API. It \
                 pushes everything: what only {name} has is replaced or removed too."
            )
        }
    };
    ui.add_space(above);
    widgets::small_muted(ui, text);
    ui.add_space(below);
}

impl App {
    /// One built-in command `peer` keeps for this computer. `in_list` says
    /// the row is in the sheet that lists them all.
    pub(super) fn offer_row(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        peer: &PeerView,
        c: &RemoteCommand,
        in_list: bool,
    ) {
        let name = &peer.peer.name;
        let push = c.builtin.as_deref() == Some(PUSH_FILES);
        let ends = between::there(peer, c);
        let lacks = match () {
            _ if push && s.project(here_for(s, c)).is_none() => {
                Some("Set up the matching project on this computer first.".into())
            }
            _ if !push && !pulls(c) => {
                Some("Update Project Transfer on this computer to use it.".into())
            }
            _ if !peer.online => Some(format!("{name} is offline.")),
            _ => None,
        };
        let idle = matches!(s.transfer, TransferState::Idle);
        let busy = || (!idle).then(|| "Another transfer is open. Finish it first.".to_string());
        let why_not = lacks.clone().or_else(busy);
        let (start, _) = rows::command(
            ui,
            ("remote command", peer.peer.id, c.project, c.id),
            |ui, _| {
                let button = Button::new(format!("▶ {}", c.label));
                let r = ui.add_enabled(why_not.is_none(), button);
                // A list of a computer's commands has one of each project's.
                let run = match in_list {
                    true => format!("Run {} in {}", c.label, c.project_name),
                    false => format!("Run {}", c.label),
                };
                let r = said::named(r, &run);
                let r = match &why_not {
                    Some(why) => r.off(why),
                    None => r,
                };
                if let (None, Some(ends)) = (&why_not, &ends) {
                    said::described(&r, ends);
                }
                super::tips::row_badge(
                    ui,
                    "Built in",
                    &row_of(peer, c, in_list),
                    match pulls(c) {
                        true => format!(
                            "{name} lets this computer copy this project's files from it, \
                             whatever else is allowed there. It runs nothing on {name}."
                        ),
                        false if push => format!(
                            "Preview a push to this project on {name}. It can replace or delete files there."
                        ),
                        false => NEWER.to_string(),
                    },
                );
                // An off button takes no focus: its reason in words. An
                // open transfer is in front of the row and says so itself.
                if let Some(why) = &lacks {
                    super::tips::reason(ui, why);
                }
                r.clicked()
            },
            |links| {
                self.history_button(
                    links,
                    s,
                    c.project,
                    crate::model::groups::Row::There(peer.peer.id, c.id),
                    &format!("{} on {name}", c.label),
                    in_list,
                )
            },
        );
        if let Some(ends) = &ends {
            between::line(ui, ends);
        }
        if c.gated {
            widgets::small_muted(ui, format!("Gated · Requires approval on {name}."));
        }
        if let Some(description) = crate::remote_commands::file_description(c) {
            widgets::small_muted(ui, description);
        }
        if start {
            let project = here_for(s, c);
            if s.project(project).is_none() {
                // Selected once the pull has made it here.
                self.view.select_when_added = Some(project);
            }
            // The list gives way to the pull's preview.
            self.view.sheet = Sheet::None;
            self.start_transfer(
                s,
                project,
                if push {
                    TransferKind::Push
                } else {
                    TransferKind::Pull
                },
            );
        }
    }
}
