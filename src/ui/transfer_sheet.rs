//! The large sheet over the project view for a transfer: comparing, the
//! preview, progress, and the result.

use super::preview_view::Picked;
use super::theme::Palette;
use super::widgets::{self, plural};
use super::{
    App, Sheet, dialogs, file_view, preview, preview_view, pull_offer, transfer_failed,
    transfer_running,
};
use crate::core::{Action, BatchStep, TransferState, UiState, left_unticked};
use crate::model::Direction;
use crate::transfer::{Preview, Summary};
use crate::units::{size, speed, took};
use crate::viewer::{FileAsk, FileView};
use egui::{RichText, Ui};
use std::time::Duration;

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
        let busy_here = self.view.sheet != Sheet::None || self.view.confirm.is_some();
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
            TransferState::Idle => return,
            TransferState::Batch(b) => self.batch_sheet(ui, s, b, wide),
            TransferState::Preparing => {
                let r = dialogs::sheet(ui, "transfer_preparing", width, true, |ui| {
                    title(ui, s, "Comparing folders");
                    ui.horizontal(|ui| {
                        ui.spinner();
                        widgets::muted(
                            ui,
                            format!(
                                "Scanning {project} here and on {peer}. Nothing is written yet."
                            ),
                        );
                    });
                    pull_offer::by_program(ui, s, 6.0, 0.0);
                    cancel_row(ui, "Cancel")
                });
                (r.inner || r.dismissed).then_some(Action::CancelTransfer)
            }
            TransferState::Ready(p) => {
                let title = match dir {
                    Direction::Push => format!("Push {project} to {peer}"),
                    Direction::Pull => format!("Pull {project} from {peer}"),
                };
                let r = dialogs::sheet(ui, "transfer_ready", wide, true, |ui| {
                    dialogs::sheet_title(ui, &title);
                    if let Some(choice) = &p.sync {
                        widgets::muted(ui, choice.reason(&peer));
                    }
                    ready(ui, p, &peer)
                });
                let (answer, picked) = r.inner;
                match picked {
                    Some(Picked::Ignore(d)) => self.view.ignore = Some(*d),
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
                    None => {}
                }
                self.ignore_sheet(ui, s, &[(None, p)], &peer);
                if let Some(v) = &s.file_view {
                    let (folder, tick) = (folder_of(p, v), viewed_tick(p, v));
                    if let Some(a) =
                        file_view::sheet(ui, v, p.request.direction, &peer, folder, tick)
                    {
                        self.act(a);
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
                    pull_offer::by_program(ui, s, 0.0, 8.0);
                    transfer_running::body(ui, *done, *total, *files, current, *started, *left)
                });
                r.inner.then_some(Action::CancelTransfer)
            }
            TransferState::Finished(sum) => {
                let r = dialogs::sheet(ui, "transfer_finished", width, true, |ui| {
                    dialogs::sheet_title(ui, "Transfer finished");
                    dialogs::sheet_body(ui, |ui| finished(ui, sum, dir, &peer));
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
        Some(_) => dialogs::sheet_title_unasked(ui, title),
        None => dialogs::sheet_title(ui, title),
    }
}

/// The preview, and what was picked in it.
fn ready(ui: &mut Ui, p: &Preview, peer: &str) -> (Option<bool>, Option<Picked>) {
    let pal = Palette::of(ui.ctx());
    if p.is_empty() {
        let what = match p.request.direction {
            Direction::Push => format!("Nothing to push. {peer} already matches this computer."),
            Direction::Pull => format!("Nothing to pull. This computer already matches {peer}."),
        };
        widgets::muted(ui, what);
        preview_view::folder_lines(ui, p);
        for w in preview::warnings(p, peer) {
            ui.label(preview_view::ticks(&w, pal.changed));
        }
        return (done_row(ui).then_some(true), None);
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
        preview_view::folder_lines(ui, p);
        for w in preview::warnings(p, peer) {
            ui.label(preview_view::ticks(&w, pal.changed));
        }
        return (
            dialogs::button_row(ui, &description_only, false, true),
            None,
        );
    }
    // However long, the buttons stay in the window and the rest scrolls.
    let picked = dialogs::sheet_text(ui, "Preview", |ui| {
        if p.description {
            widgets::muted(ui, description);
        }
        let picked = preview_view::show(ui, p, peer);
        // With every line unticked, only the description can still go.
        if p.all_unticked() && !p.description {
            let what = match p.request.direction {
                Direction::Push => "push",
                Direction::Pull => "pull",
            };
            let note = format!(
                "Every line is unticked, so there is nothing to {what}. Tick one to {what} it."
            );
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
    let go = dialogs::button_row(ui, &label, removes, p.does_something());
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

fn finished(ui: &mut Ui, sum: &Summary, dir: Direction, peer: &str) {
    let pal = Palette::of(ui.ctx());
    let verb = match dir {
        Direction::Push => format!("Pushed {} to {peer}", plural(sum.files, "file", "files")),
        Direction::Pull => format!("Pulled {} from {peer}", plural(sum.files, "file", "files")),
    };
    let elapsed = Duration::from_millis(sum.took_ms);
    ui.label(RichText::new(format!("{verb} in {}.", took(elapsed))).color(pal.ink));
    if sum.removed > 0 {
        widgets::muted(
            ui,
            format!(
                "Removed {}.",
                plural(sum.removed, "file or folder", "files or folders")
            ),
        );
    }
    if let Some(left) = left_unticked(sum.unticked) {
        widgets::muted(ui, left);
    }
    let sent = match speed(sum.bytes, elapsed) {
        Some(rate) => format!("{} sent at {rate}.", size(sum.bytes)),
        None => format!("{} sent.", size(sum.bytes)),
    };
    widgets::small_muted(ui, sent);
    for (head, failed) in transfer_failed::by_computer(&sum.failures, peer) {
        ui.add_space(8.0);
        ui.label(RichText::new(&head).color(pal.removed));
        super::scroll::text(
            ui,
            &head,
            head.trim_end_matches(':'),
            egui::ScrollArea::vertical().max_height(160.0),
            |ui| {
                for f in failed {
                    ui.label(widgets::mono(&f.rel).color(pal.ink));
                    widgets::small_muted(ui, &f.why);
                }
            },
        );
    }
}

pub(super) fn cancel_row(ui: &mut Ui, label: &str) -> bool {
    ui.add_space(12.0);
    dialogs::right_row(ui, |ui| ui.button(label).clicked()).inner
}

pub(super) fn done_row(ui: &mut Ui) -> bool {
    ui.add_space(12.0);
    dialogs::right_row(ui, |ui| widgets::primary(ui, "Done").clicked()).inner
}
