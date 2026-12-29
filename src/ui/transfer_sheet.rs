//! The large sheet over the project view for a transfer: comparing, the
//! preview, progress, and the result.

use super::file_view::Over;
use super::preview_folders::folder_lines;
use super::preview_keys;
use super::preview_view::Picked;
use super::said;
use super::side_marks;
use super::theme::Palette;
use super::widgets;
use super::{
    App, Sheet, dialogs, file_view, page_viewer, preview, preview_find, preview_view, pull_offer,
    transfer_failed, transfer_running,
};
use crate::core::{Action, BatchStep, TransferState, UiState};
use crate::model::Direction;
use crate::transfer::Preview;
use crate::viewer::{FileAsk, FileView};
use egui::{RichText, Ui};

const WIDTH: f32 = 680.0;

impl App {
    pub(super) fn transfer_sheet(&mut self, ui: &mut Ui, s: &UiState) {
        // The ignore dialog goes with an open preview, of one project or
        // of a batch.
        let previewing = match &s.transfer {
            TransferState::Ready(_) => true,
            TransferState::Batch(b) => b.step == BatchStep::Ready,
            _ => false,
        };
        if !previewing {
            self.view.ignore = None;
        }
        // A pull a program asked for doesn't come between this computer's
        // user and a sheet they have open: it shows once that is closed.
        let busy_here = self.view.sheet != Sheet::None
            || self.view.confirm.is_some()
            || page_viewer::open(s).is_some();
        if s.by_program.is_some() && busy_here {
            return;
        }
        let req = s.by_program.clone().or(self.view.last_request.clone());
        let peer = req
            .as_ref()
            .and_then(|r| s.peer(r.peer))
            .map(|p| p.peer.name.clone())
            .unwrap_or_else(|| "the other computer".into());
        // A pull of a project that is not here yet is named by the peer's copy.
        let project = req
            .as_ref()
            .and_then(|r| {
                // A matched project is still under its old id here until
                // the transfer runs.
                let old = self.view.follow.filter(|(_, to)| *to == r.project);
                s.project(r.project)
                    .or_else(|| old.and_then(|(from, _)| s.project(from)))
                    .map(|p| p.name.clone())
                    .or_else(|| s.remote_projects.get(&r.project).map(|p| p.name.clone()))
            })
            .unwrap_or_else(|| "the project".into());
        let dir = req.as_ref().map_or(Direction::Push, |r| r.direction);
        let wide = ui.ctx().content_rect().width().min(WIDTH + 48.0) - 48.0;
        // Only the preview needs the room; progress and results stay compact.
        let width = wide.min(520.0);

        let action = match &s.transfer {
            TransferState::Idle => {
                self.view.preview_find.clear();
                return;
            }
            TransferState::Batch(b) => self.batch_sheet(ui, s, b, wide),
            TransferState::Preparing => {
                let asks = req
                    .as_ref()
                    .map_or("", |r| pull_offer::asks_first(s, r.peer, r.project, dir));
                let r = dialogs::sheet(ui, "transfer_preparing", width, true, |ui| {
                    title(ui, s, "Comparing folders");
                    said::busy(
                        ui,
                        format!(
                            "Scanning {project} here and on {peer}.{asks} Nothing is written yet."
                        ),
                    );
                    pull_offer::by_program(ui, s, 6.0, 0.0);
                    cancel_row(ui, "Cancel")
                });
                (r.inner || r.dismissed).then_some(Action::CancelTransfer)
            }
            TransferState::Ready(p) => {
                self.compare_first(p);
                let title = match dir {
                    Direction::Push => format!("Push {project} to {peer}"),
                    Direction::Pull => format!("Pull {project} from {peer}"),
                };
                let r = dialogs::sheet(ui, "transfer_ready", wide, true, |ui| {
                    dialogs::sheet_title(ui, &title);
                    side_marks::flow(ui, dir, &peer);
                    if let Some(choice) = &p.sync {
                        widgets::muted(ui, choice.reason(&peer));
                    }
                    ready(ui, p, &peer, &mut self.view.preview_find)
                });
                let (answer, picked) = r.inner;
                match picked {
                    Some(Picked::Ignore(mut d)) => {
                        d.scope = Some(p.local_id());
                        self.view.ignore = Some(*d);
                    }
                    Some(Picked::Open {
                        folder,
                        rel,
                        copies,
                    }) => self.act(Action::OpenFile(FileAsk::new(p, folder, &rel, copies))),
                    Some(Picked::Tick {
                        folder,
                        rel,
                        ticked,
                    }) => self.act(Picked::tick(p, folder, rel, ticked)),
                    Some(Picked::Ticks { lines, ticked }) => {
                        self.act(Picked::ticks(p, lines, ticked))
                    }
                    None => {}
                }
                self.ignore_sheet(ui, s, &[(None, p)], &peer);
                if let Some(v) = &s.file_view {
                    let over = Over {
                        peer: &peer,
                        folder: folder_of(p, v),
                        tick: viewed_tick(p, v),
                        wrap: !s.me.unwrapped,
                        steps: preview_find::steps(p, &peer, &self.view.preview_find, v),
                        still: self.view.viewed.follow(ui.ctx(), Some(v)),
                    };
                    if let Some(asks) = file_view::sheet(ui, v, &over) {
                        self.act(asks.action(&v.ask));
                    }
                }
                match (r.dismissed, answer) {
                    (true, _) | (_, Some(false)) => Some(Action::CancelTransfer),
                    (_, Some(true)) if p.is_empty() => Some(Action::DismissTransfer),
                    (_, Some(true)) => Some(Action::Execute),
                    _ => None,
                }
            }
            TransferState::Running {
                done,
                total,
                files,
                current,
                started,
                left,
            } => {
                let title = match dir {
                    Direction::Push => format!("Pushing {project} to {peer}"),
                    Direction::Pull => format!("Pulling {project} from {peer}"),
                };
                let r = dialogs::sheet(ui, "transfer_running", width, false, |ui| {
                    self::title(ui, s, &title);
                    side_marks::flow(ui, dir, &peer);
                    pull_offer::by_program(ui, s, 0.0, 8.0);
                    transfer_running::body(ui, *done, *total, *files, current, *started, *left)
                });
                r.inner.then_some(Action::CancelTransfer)
            }
            TransferState::Finished(sum) => {
                let r = dialogs::sheet(ui, "transfer_finished", width, true, |ui| {
                    dialogs::sheet_title(ui, "Transfer finished");
                    dialogs::sheet_body(ui, |ui| {
                        super::transfer_done::finished(ui, sum, dir, &peer)
                    });
                    done_row(ui)
                });
                (r.inner || r.dismissed).then_some(Action::DismissTransfer)
            }
            TransferState::Failed(stopped) => {
                let r = dialogs::sheet(ui, "transfer_failed", width, true, |ui| {
                    transfer_failed::body(ui, stopped, &peer)
                });
                (r.inner || r.dismissed).then_some(Action::DismissTransfer)
            }
        };
        if let Some(a) = action {
            self.act(a);
        }
    }
}

/// The title of a step this computer's user may not have asked for: a
/// program can start a pull.
fn title(ui: &mut Ui, s: &UiState, title: &str) {
    match s.by_program {
        Some(_) => {
            dialogs::sheet_title_unasked(ui, title);
        }
        None => dialogs::sheet_title(ui, title),
    }
}

/// The preview, and what was picked in it.
fn ready(
    ui: &mut Ui,
    p: &Preview,
    peer: &str,
    find: &mut String,
) -> (Option<bool>, Option<Picked>) {
    let pal = Palette::of(ui.ctx());
    if p.is_empty() {
        let what = match p.request.direction {
            Direction::Push => format!("Nothing to push. {peer} already matches this computer."),
            Direction::Pull => format!("Nothing to pull. This computer already matches {peer}."),
        };
        widgets::muted(ui, what);
        folder_lines(ui, p, peer);
        for w in preview::warnings(p, peer) {
            ui.label(preview_view::ticks(&w, pal.changed));
        }
        let explain = preview_view::explain(ui);
        return (done_row(ui).then_some(true), explain);
    }
    let description = match p.request.direction {
        Direction::Push => format!("The description on {peer} is replaced with this one."),
        Direction::Pull => format!("The description here is replaced with the one on {peer}."),
    };
    let description_only = match p.request.direction {
        Direction::Push => format!("Push the description to {peer}"),
        Direction::Pull => format!("Pull the description from {peer}"),
    };
    if p.files_match() {
        // Only the description differs; the transfer still carries it.
        widgets::muted(ui, "The files already match.");
        widgets::muted(ui, description);
        folder_lines(ui, p, peer);
        for w in preview::warnings(p, peer) {
            ui.label(preview_view::ticks(&w, pal.changed));
        }
        let explain = preview_view::explain(ui);
        let go = preview_keys::start_row(ui, &description_only, false, true);
        return (go, explain);
    }
    // However long, the buttons stay in the window and the rest scrolls.
    let picked = dialogs::sheet_text(ui, "Preview", |ui| {
        if p.description {
            widgets::muted(ui, description);
        }
        if p.request.only_chosen {
            let note = match p.description {
                true => "Only the files you tick go with it. The commands stay as they are.",
                false => {
                    "Only the files you tick go. The description and the commands stay as they are."
                }
            };
            widgets::muted(ui, note);
        }
        let picked = preview_view::show(ui, p, peer, find);
        // With every line unticked, only the description can still go.
        if p.all_unticked() && !p.description {
            let what = match p.request.direction {
                Direction::Push => "push",
                Direction::Pull => "pull",
            };
            let note = match p.request.only_chosen {
                true => format!("Nothing is ticked yet. Tick a file to {what} it."),
                false => format!(
                    "Every line is unticked, so there is nothing to {what}. Tick one to {what} it."
                ),
            };
            ui.label(RichText::new(note).color(pal.changed));
        }
        picked
    });
    let label = if p.all_unticked() && p.description {
        description_only
    } else {
        preview::confirm_label(p, peer)
    };
    let removes = p.counts().removed_files > 0;
    let go = preview_keys::start_row(ui, &label, removes, p.does_something());
    (go, picked)
}

/// The viewed file's folder, when the project has more than one: two
/// folders can hold files with the same path.
pub(super) fn folder_of<'a>(p: &'a Preview, v: &FileView) -> Option<&'a str> {
    let f = p.folders.iter().find(|f| f.folder == v.ask.folder)?;
    (p.folders.len() > 1).then_some(f.name.as_str())
}

/// The viewed file's box, as its line has it.
pub(super) fn viewed_tick(p: &Preview, v: &FileView) -> Option<preview::Tick> {
    let f = p.folders.iter().find(|f| f.folder == v.ask.folder)?;
    Some(preview::tick_of(f, &v.ask.rel))
}

pub(super) fn cancel_row(ui: &mut Ui, label: &str) -> bool {
    ui.add_space(12.0);
    dialogs::right_row(ui, |ui| ui.button(label).clicked()).inner
}

pub(super) fn done_row(ui: &mut Ui) -> bool {
    ui.add_space(12.0);
    dialogs::right_row(ui, |ui| widgets::primary(ui, "Done").clicked()).inner
}
