//! The sheet over the window for a batch: comparing its projects, the
//! preview of them all (`batch_preview`), progress, and each one's result.

use super::batch_preview::{self, Pick};
use super::file_view::Over;
use super::said;
use super::theme::Palette;
use super::transfer_sheet::{cancel_row, done_row, folder_of, viewed_tick};
use super::widgets::{self, plural};
use super::{
    App, dialogs, file_view, preview_notes, pull_offer, rows, transfer_failed, transfer_running,
};
use crate::core::{Action, Batch, BatchItem, BatchStep, ItemState, UiState, left_unticked};
use crate::model::{Direction, TransferKind};
use crate::transfer::Summary;
use crate::units::{size, speed, took, written};
use egui::{Label, ProgressBar, RichText, Ui};
use std::time::Duration;

/// Lines of failures shown under a project's result; the log has them all.
const FAILURES_SHOWN: usize = 20;

impl App {
    /// The open batch's sheet, `wide` at most; returns what it asks of the
    /// core.
    pub(super) fn batch_sheet(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        b: &Batch,
        wide: f32,
    ) -> Option<Action> {
        let peer = s
            .peer(b.peer)
            .map_or_else(|| "the other computer".into(), |p| p.peer.name.clone());
        // Only the preview needs the room; the rest stay compact.
        let width = wide.min(520.0);
        // Comparing many projects can take minutes, which a stray click
        // beside the sheet must not throw away: only Cancel closes it.
        match &b.step {
            BatchStep::Comparing => {
                let r = dialogs::sheet(ui, "batch_comparing", width, false, |ui| {
                    comparing(ui, s, b, &peer)
                });
                r.inner.then_some(Action::CancelTransfer)
            }
            BatchStep::Ready => self.batch_ready(ui, s, b, &peer, wide),
            BatchStep::Running(u) => {
                let r = dialogs::sheet(ui, "batch_running", width, false, |ui| {
                    dialogs::sheet_title(ui, &running_title(b, &peer));
                    flow(ui, b, &peer);
                    now_line(ui, b);
                    ui.add_space(4.0);
                    let (done, total, files) = (u.done, u.total, u.files);
                    transfer_running::body(ui, done, total, files, &u.current, u.started, u.left)
                });
                r.inner.then_some(Action::CancelTransfer)
            }
            BatchStep::Finished { took } => {
                let r = dialogs::sheet(ui, "batch_finished", wide.min(600.0), true, |ui| {
                    finished(ui, b, *took, &peer)
                });
                (r.inner || r.dismissed).then_some(Action::DismissTransfer)
            }
        }
    }

    /// The preview of every project, with the ignore dialog and the file
    /// viewer over it.
    fn batch_ready(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        b: &Batch,
        peer: &str,
        wide: f32,
    ) -> Option<Action> {
        let r = dialogs::sheet(ui, "batch_ready", wide, b.nothing_to_do(), |ui| {
            batch_preview::show(ui, b, peer)
        });
        let (answer, picked) = r.inner;
        match picked {
            Some(Pick::Open(ask)) => self.act(Action::OpenFile(ask)),
            Some(Pick::Ignore(d)) => self.view.ignore = Some(*d),
            Some(Pick::Tick(a)) => self.act(a),
            None => {}
        }
        if let Some(draft) = &self.view.ignore {
            // An ignored path may be the very reason a project already matches.
            let over: Vec<_> = if draft.explain.is_some() {
                b.items
                    .iter()
                    .filter_map(|i| Some((Some(i.name.as_str()), i.preview.as_deref()?)))
                    .collect()
            } else {
                b.to_run()
                    .map(|(i, p)| (Some(i.name.as_str()), p))
                    .collect()
            };
            self.ignore_sheet(ui, s, &over, peer);
        }
        let open = s.file_view.as_ref().and_then(|v| {
            let p = b
                .items
                .iter()
                .filter_map(|i| i.preview.as_deref())
                .find(|p| p.request.project == v.ask.project)?;
            Some((v, p))
        });
        if let Some((v, p)) = open {
            let over = Over {
                peer,
                folder: folder_of(p, v),
                tick: viewed_tick(p, v),
                wrap: !s.me.unwrapped,
                ..Default::default()
            };
            if let Some(asks) = file_view::sheet(ui, v, &over) {
                self.act(asks.action(&v.ask));
            }
        }
        match (r.dismissed, answer) {
            (true, _) | (_, Some(false)) => Some(Action::CancelTransfer),
            (_, Some(true)) if b.nothing_to_do() => Some(Action::DismissTransfer),
            (_, Some(true)) => Some(Action::Execute),
            _ => None,
        }
    }
}

/// True when Cancel was clicked.
fn comparing(ui: &mut Ui, s: &UiState, b: &Batch, peer: &str) -> bool {
    dialogs::sheet_title(ui, "Comparing projects");
    let total = b.items.len();
    let compared = b
        .items
        .iter()
        .filter(|i| !matches!(i.state, ItemState::Waiting | ItemState::Comparing))
        .count();
    let direction = match b.kind {
        TransferKind::Pull => Direction::Pull,
        TransferKind::Push | TransferKind::Sync => Direction::Push,
    };
    let text = match b.items.iter().find(|i| i.state == ItemState::Comparing) {
        Some(i) => format!(
            "Scanning {} here and on {peer}, {} of {total}.{} Nothing is written yet.",
            i.name,
            compared + 1,
            pull_offer::asks_first(s, b.peer, i.project, direction)
        ),
        None => format!("Reaching {peer}. Nothing is written yet."),
    };
    said::busy(ui, text);
    ui.add_space(6.0);
    let done = compared as f32 / total.max(1) as f32;
    // The accent, 3:1 against the track and the sheet; egui's own fill
    // is a tint that stood out from neither.
    let route = Palette::of(ui.ctx()).route;
    let bar = ui.add(ProgressBar::new(done).desired_height(8.0).fill(route));
    said::progress(ui, &bar, "Projects compared");
    cancel_row(ui, "Cancel")
}

/// "Pushing 3 projects to Desktop Swift Heron".
fn running_title(b: &Batch, peer: &str) -> String {
    let n = plural(b.to_run().count() as u64, "project", "projects");
    match b.kind {
        TransferKind::Push => format!("Pushing {n} to {peer}"),
        TransferKind::Pull => format!("Pulling {n} from {peer}"),
        TransferKind::Sync => format!("Syncing {n} with {peer}"),
    }
}

/// The project in hand, "Pushing garden-planner, 2 of 3". Always one
/// line, so the sheet keeps its height between projects.
fn now_line(ui: &mut Ui, b: &Batch) {
    let pal = Palette::of(ui.ctx());
    let runs: Vec<_> = b.to_run().collect();
    let at = runs
        .iter()
        .position(|(i, _)| matches!(i.state, ItemState::Running | ItemState::Ready))
        .unwrap_or(runs.len().saturating_sub(1));
    let Some((item, p)) = runs.get(at) else {
        return;
    };
    let verb = match p.request.direction {
        Direction::Push => "Pushing",
        Direction::Pull => "Pulling",
    };
    let text = format!("{verb} {}, {} of {}", item.name, at + 1, runs.len());
    ui.add(Label::new(RichText::new(text).color(pal.ink)).truncate());
}

/// Each project's result. True when Done was clicked.
fn finished(ui: &mut Ui, b: &Batch, took_all: Duration, peer: &str) -> bool {
    let pal = Palette::of(ui.ctx());
    let stopped = b.stopped();
    let unstarted = b.items.iter().any(|i| i.state == ItemState::NotStarted);
    let title = match (stopped, unstarted) {
        (_, true) => "The transfers stopped",
        (true, false) => "Some transfers stopped",
        (false, false) => "Transfers finished",
    };
    dialogs::sheet_title(ui, title);
    // However many projects, the button stays in the window.
    dialogs::sheet_text(ui, "Results", |ui| {
        for item in &b.items {
            result(ui, item, peer);
        }
        let bytes: u64 = b
            .items
            .iter()
            .filter_map(|i| match &i.state {
                ItemState::Done(sum) => Some(sum.bytes),
                _ => None,
            })
            .sum();
        ui.add_space(4.0);
        let sent = match speed(bytes, took_all) {
            Some(rate) => format!("{} sent at {rate} in {}.", size(bytes), took(took_all)),
            None => format!("{} sent in {}.", size(bytes), took(took_all)),
        };
        widgets::small_muted(ui, sent);
        if stopped {
            ui.add(
                Label::new(
                    RichText::new(
                        "Files already copied stay in place. Transfer the rest again to finish.",
                    )
                    .small()
                    .color(pal.muted()),
                )
                .wrap(),
            );
        }
    });
    done_row(ui)
}

/// One project's line: what moved, or why nothing did.
fn result(ui: &mut Ui, item: &BatchItem, peer: &str) {
    let pal = Palette::of(ui.ctx());
    let preview = item.preview.as_deref();
    let (text, color) = match (&item.state, preview) {
        (ItemState::Done(sum), Some(p)) => (done_text(sum, p.request.direction, peer), pal.ink),
        (ItemState::Failed(why), _) => (format!("Stopped: {why}"), pal.removed),
        (ItemState::LeftOut(why), _) => (format!("Left out. {why}"), pal.muted()),
        (_, Some(p)) if p.is_empty() => {
            let but = preview_notes::but_skipped([p]);
            (format!("Already matched{but}."), pal.muted())
        }
        _ => ("Not started.".to_string(), pal.muted()),
    };
    rows::text(ui, |ui| {
        ui.label(RichText::new(&item.name).strong().color(pal.ink));
        ui.add(Label::new(super::preview_view::ticks(&text, color)).wrap());
    });
    if let ItemState::Done(sum) = &item.state
        && !sum.failures.is_empty()
    {
        let mut room = FAILURES_SHOWN;
        for (head, failed) in transfer_failed::by_computer(&sum.failures, peer) {
            ui.label(RichText::new(head).small().color(pal.removed));
            for f in failed.iter().take(room) {
                rows::text(ui, |ui| {
                    ui.label(widgets::mono(&f.rel).color(pal.ink));
                    widgets::small_muted(ui, &f.why);
                });
            }
            room = room.saturating_sub(failed.len());
        }
        if sum.failures.len() > FAILURES_SHOWN {
            widgets::small_muted(
                ui,
                format!(
                    "And {} more. The log folder in Settings has them all.",
                    sum.failures.len() - FAILURES_SHOWN
                ),
            );
        }
    }
    ui.add_space(8.0);
}

/// "Pushed 42 files to Desktop in 3.1 s. Removed 2 files or folders on Desktop."
fn done_text(sum: &Summary, d: Direction, peer: &str) -> String {
    let went = written(sum.files, sum.folders);
    let mut text = match d {
        Direction::Push => format!("Pushed {went} to {peer}"),
        Direction::Pull => format!("Pulled {went} from {peer}"),
    };
    text.push_str(&format!(
        " in {}.",
        took(Duration::from_millis(sum.took_ms))
    ));
    if sum.removed > 0 {
        let removed = plural(sum.removed, "file or folder", "files or folders");
        let at = match d {
            Direction::Push => peer,
            Direction::Pull => widgets::this_computer(),
        };
        text.push_str(&format!(" Removed {removed} on {at}."));
    }
    if let Some(left) = left_unticked(sum.unticked) {
        text.push(' ');
        text.push_str(&left);
    }
    text
}

/// From which computer to which. In a sync each project goes its own way,
/// which its part of the preview says.
pub(super) fn flow(ui: &mut Ui, b: &Batch, peer: &str) {
    let way = match b.kind {
        TransferKind::Push => crate::model::Direction::Push,
        TransferKind::Pull => crate::model::Direction::Pull,
        TransferKind::Sync => return,
    };
    super::side_marks::flow(ui, way, peer);
}
