//! Push, Sync and Pull, each with the one-line reason when it cannot run.

use super::theme::Palette;
use super::tick_mark;
use super::tips::Tips as _;
use super::tour::{self, Target};
use super::widgets;
use super::{App, Confirm, focus, links, pair_again, pull_offer};
use crate::core::{Action, TransferState, UiState};
use crate::model::{Direction, Project, ProjectId, TransferKind};
use crate::transfer::TransferRequest;
use egui::{RichText, TextWrapMode, Ui};

#[path = "transfer_button.rs"]
mod button;

const SYNC_HELP: &str =
    "Exchanges this project's folders, description and commands. No files are copied.";
const SYNC_TRANSFER_HELP: &str = "Pushes or pulls, whichever way has more files with newer \
     changes. The preview says which before anything moves.";

/// Why a push or pull can't start right now, or None when it can.
pub fn blocked(s: &UiState, p: &Project, dir: Direction) -> Option<String> {
    // Pull files stands in for leave to pull, for this project alone.
    let offered = match dir {
        Direction::Pull => pull_offer::for_local(s, p.id),
        Direction::Push => pull_offer::may_push(s, p.id),
    };
    peer_stops(s, dir, "", offered).or_else(|| {
        let none_here = p.folders.iter().all(|f| f.local_path.is_none());
        (dir == Direction::Push && none_here)
            .then(|| "None of this project's folders are on this computer yet.".into())
    })
}

/// Why Sync can't start right now. It may go either way, so it needs what
/// a push and a pull both need from the peer; a project with no folder
/// here can still sync, by pulling.
pub fn sync_transfer_blocked(s: &UiState) -> Option<String> {
    let needs = ", which syncing needs";
    let push = peer_blocked(s, Direction::Push, needs);
    let pull = peer_blocked(s, Direction::Pull, needs);
    // Every other reason reads the same both ways, so two different ones
    // are the two permissions: say both at once.
    if let (Some(a), Some(b), Some(name)) = (&push, &pull, super::peer_name(s))
        && a != b
    {
        return Some(format!(
            "{name} doesn't allow pushes from or pulls to this computer, which syncing needs. \
             Allow both on {name}."
        ));
    }
    push.or(pull)
}

/// Why the button for `kind` can't start right now, or None when it can.
pub fn blocked_kind(s: &UiState, p: &Project, kind: TransferKind) -> Option<String> {
    match kind {
        TransferKind::Push => blocked(s, p, Direction::Push),
        TransferKind::Pull => blocked(s, p, Direction::Pull),
        TransferKind::Sync => sync_transfer_blocked(s),
    }
}

/// Why "Sync details" can't run right now. It needs what a push needs from
/// the peer, but a project with no folder here still has details to send.
pub fn sync_blocked(s: &UiState) -> Option<String> {
    peer_blocked(s, Direction::Push, ", which syncing details needs")
}

/// What the selected peer, its permissions or an open transfer stand in
/// the way of; `needs` goes after a missing permission.
pub(super) fn peer_blocked(s: &UiState, dir: Direction, needs: &str) -> Option<String> {
    peer_stops(s, dir, needs, false)
}

/// `peer_blocked`, for a pull the peer `offered` through Pull files, which
/// needs no other permission.
pub(super) fn peer_stops(
    s: &UiState,
    dir: Direction,
    needs: &str,
    offered: bool,
) -> Option<String> {
    let Some(peer) = s.selected_peer.and_then(|id| s.peer(id)) else {
        return Some(if s.peers.is_empty() {
            "Pair a computer first. Open the menu in the bar above.".into()
        } else {
            "Choose a computer in the bar above.".into()
        });
    };
    let name = &peer.peer.name;
    if !peer.online {
        let then = "Open Project Transfer there to continue.";
        return Some(pair_again::out_of_reach(peer, then));
    }
    if !matches!(s.transfer, TransferState::Idle) {
        return Some("Another transfer is open. Finish it first.".into());
    }
    match dir {
        Direction::Push if !peer.peer.granted.may_push_to_me && !offered => Some(format!(
            "{name} doesn't allow pushes from this computer{needs}. Allow it on {name}."
        )),
        Direction::Pull if !peer.peer.granted.may_pull_from_me && !offered => Some(format!(
            "{name} doesn't allow pulls to this computer{needs}. Allow it on {name}."
        )),
        _ => None,
    }
}

/// The least room a note beside the Sync details button reads well in.
const NOTE_BESIDE: f32 = 240.0;

/// How wide `text` is on a button, on one line.
fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    let color = ui.visuals().text_color();
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, color))
        .size()
        .x
}

/// The order of the three transfer buttons, left to right.
pub(super) const KINDS: [TransferKind; 3] =
    [TransferKind::Push, TransferKind::Sync, TransferKind::Pull];

/// Push, Sync and Pull side by side, in the order of `KINDS`. Each takes
/// (why it can't start, a note) and shows whichever it has under it; a
/// reason all three share reads once, below them. Returns the one clicked.
pub(super) fn transfer_buttons(
    ui: &mut Ui,
    peer: &str,
    words: &[(Option<String>, Option<String>); 3],
) -> Option<TransferKind> {
    let pal = Palette::of(ui.ctx());
    let reasons = words.each_ref().map(|(why, _)| why);
    let shared = reasons[0].is_some() && reasons.iter().all(|r| *r == reasons[0]);
    let labels = KINDS.map(|kind| match kind {
        TransferKind::Pull => format!("Pull from {peer}"),
        TransferKind::Sync => format!("Sync with {peer}"),
        TransferKind::Push => format!("Push to {peer}"),
    });
    // Side by side, a name that doesn't fit going on to a second line; zoomed
    // in, or in a narrow window, one under the other, as wide as the project.
    let pad = 2.0 * ui.spacing().button_padding.x;
    let each = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0 - pad;
    let widest = labels
        .iter()
        .map(|l| text_width(ui, l, super::theme::action_font()))
        .fold(0.0, f32::max);
    let icons = widest + button::ROOM <= each;
    let side_by_side = widest <= 2.0 * each;
    let line = ui.text_style_height(&egui::TextStyle::Button);
    let height = if side_by_side && widest > each {
        36.0 + line
    } else {
        36.0
    };
    let mut start = None;
    // Beside the others or under them, each keeps its id and so the keyboard.
    let ids = ui.scope_id();
    let mut one = |ui: &mut Ui, i: usize| {
        let (kind, (reason, note)) = (KINDS[i], &words[i]);
        let id = ids.with(("start", i));
        let part = |ui: &mut Ui| {
            let r = ui
                .add_enabled_ui(reason.is_none(), |ui| {
                    widgets::glowing(ui, pal.primary, |ui| {
                        button::show(ui, &labels[i], pal.primary, height, icons.then_some(kind))
                    })
                })
                .inner;
            let target = match kind {
                TransferKind::Pull => Target::Pull,
                TransferKind::Push => Target::Push,
                TransferKind::Sync => Target::Sync,
            };
            tour::mark(ui, target, &r);
            let r = match kind {
                TransferKind::Sync => r.tip(SYNC_TRANSFER_HELP),
                _ => r,
            };
            if r.clicked() {
                start = Some(kind);
            }
            let under = match reason {
                Some(_) if shared => None,
                Some(why) => Some(why),
                None => note.as_ref(),
            };
            if let Some(text) = under {
                ui.add(egui::Label::new(RichText::new(text).small().color(pal.muted())).wrap());
            }
        };
        focus::keep_as(ui, id, |ui| ui.vertical(part));
    };
    if side_by_side {
        ui.columns(3, |cols| (0..3).for_each(|i| one(&mut cols[i], i)));
    } else {
        (0..3).for_each(|i| one(ui, i));
    }
    if shared && let Some(why) = reasons[0] {
        ui.label(RichText::new(why).small().color(pal.muted()));
    }
    start
}

impl App {
    pub(super) fn transfer_bar(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let peer = super::peer_name(s).unwrap_or_else(|| "the other computer".into());
        let words = KINDS.map(|k| (blocked_kind(s, p, k), None));
        // One part, however many reasons show in it: they come and go with
        // the other computer, and what follows keeps the keyboard.
        let start = focus::keep(ui, "buttons", |ui| {
            let start = transfer_buttons(ui, &peer, &words);
            if let Some(waiting) = self.dock_waiting(s) {
                widgets::small_muted(ui, waiting);
            }
            start
        });
        if let Some(kind) = start {
            self.start_transfer(s, p.id, kind);
        }
        ui.add_space(6.0);
        // Alone in its row or not, the box keeps the keyboard, and so does
        // what follows.
        focus::keep(ui, "send everything", |ui| {
            let own = ui.scope_id().with("box");
            let mut everything =
                |ui: &mut Ui| focus::keep_as(ui, own, |ui| self.send_everything_row(ui, true));
            if s.me.hide_tours {
                return everything(ui);
            }
            // Stack the button below the checkbox and its explanation before
            // they push the whole project wider than its scroll area.
            let row = super::rows::Ends::new(ui, "transfer tour").least(290.);
            row.show(ui, everything, |ui| tour::offer(ui, tour::Topic::Transfers));
        });
        ui.add_space(8.0);
        self.sync_row(ui, s, p, &peer);
    }

    /// The tick that skips the ignore list for the next transfer, which
    /// asks first, and for one project the tick that has its preview start
    /// with nothing ticked, to send a few files of many that differ.
    pub(super) fn send_everything_row(&mut self, ui: &mut Ui, choose: bool) {
        // Wraps in a narrow window rather than widening the project.
        let notes = [
            "Includes ignored folders such as node_modules, next transfer only.",
            "Only files you tick in the preview go, next transfer only.",
        ];
        let said = notes[usize::from(choose && self.view.only_chosen)];
        let muted = Palette::of(ui.ctx()).muted();
        let note = |ui: &mut Ui| {
            ui.add(egui::Label::new(RichText::new(said).small().color(muted)).wrap());
        };
        // Beside both boxes the note needs more than a narrow window has.
        // Either note goes by the longer one, so that a tick moves nothing.
        let button = egui::TextStyle::Button.resolve(ui.style());
        let small = egui::TextStyle::Small.resolve(ui.style());
        let mark = ui.spacing().icon_width + ui.spacing().icon_spacing + links::gap(ui);
        let labels = ["Choose files", "Send everything"].map(|l| text_width(ui, l, button.clone()));
        let need = labels.iter().map(|l| mark + l).sum::<f32>() + text_width(ui, notes[0], small);
        // The boxes keep the keyboard as the window's width changes.
        let own = ui.scope_id().with("boxes");
        if !choose || ui.available_width() >= need {
            ui.horizontal(|ui| {
                focus::keep_as(ui, own, |ui| self.transfer_boxes(ui, choose));
                note(ui);
            });
        } else {
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    focus::keep_as(ui, own, |ui| self.transfer_boxes(ui, choose));
                });
                note(ui);
            });
        }
    }

    fn transfer_boxes(&mut self, ui: &mut Ui, choose: bool) {
        if choose {
            // What lights each box up stays clear of the other one.
            ui.spacing_mut().item_spacing.x = links::gap(ui);
            tick_mark::checkbox(ui, &mut self.view.only_chosen, "Choose files").tip(
                "Send only the files you tick in the preview. Every other change stays as \
                 it is on both computers. For the next transfer only.",
            );
        }
        let mut ticked = self.view.send_everything;
        let toggle = tick_mark::checkbox(ui, &mut ticked, "Send everything")
            .tip("Skip global and project ignores for the next transfer only.");
        tour::mark(ui, Target::Everything, &toggle);
        if toggle.changed() {
            if ticked {
                self.view.confirm = Some(Confirm::SendEverything);
            } else {
                self.view.send_everything = false;
            }
        }
    }

    /// Starts what the button for `kind` starts: the preview of a push or
    /// pull, or the look at both sides a sync takes first. The Dock menu
    /// starts transfers through here too.
    pub(super) fn start_transfer(&mut self, s: &UiState, project: ProjectId, kind: TransferKind) {
        let Some(peer) = s.selected_peer else {
            return;
        };
        let direction = match kind {
            TransferKind::Pull => Direction::Pull,
            // A sync's own direction is decided by the comparison.
            TransferKind::Push | TransferKind::Sync => Direction::Push,
        };
        let req = TransferRequest {
            peer,
            project,
            direction,
            send_everything: self.view.send_everything,
            only_chosen: self.view.only_chosen,
        };
        self.view.last_request = Some(req.clone());
        self.view.compare = None;
        self.act(match kind {
            TransferKind::Sync => Action::PrepareSync(req),
            TransferKind::Push | TransferKind::Pull => Action::Prepare(req),
        });
        self.view.send_everything = false;
        self.view.only_chosen = false;
        self.view.preview_find.clear();
    }

    /// A plain button below the filled ones: sending details is a smaller
    /// step than a transfer.
    fn sync_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project, peer: &str) {
        let pal = Palette::of(ui.ctx());
        let reason = sync_blocked(s);
        let label = format!("Sync details with {peer}");
        // A reason Pull and Push already give reads once, above.
        let note = reason
            .as_deref()
            .filter(|r| blocked(s, p, Direction::Push).as_deref() != Some(*r))
            .unwrap_or(SYNC_HELP);
        let row = |ui: &mut Ui| {
            let button = egui::Button::new(label.as_str()).wrap_mode(TextWrapMode::Wrap);
            let r = ui.add_enabled(reason.is_none(), button).tip(SYNC_HELP);
            tour::mark(ui, Target::Details, &r);
            if r.clicked() {
                self.act(Action::SyncDetails(p.id));
            }
            ui.add(egui::Label::new(RichText::new(note).small().color(pal.muted())).wrap());
        };
        // The note beside the button while it has room there to read
        // well; in a narrow window, under it, and the button's words wrap.
        let font = egui::TextStyle::Button.resolve(ui.style());
        let button = text_width(ui, &label, font) + 2.0 * ui.spacing().button_padding.x;
        if ui.available_width() - button >= NOTE_BESIDE {
            ui.horizontal(row);
        } else {
            ui.vertical(row);
        }
    }
}
