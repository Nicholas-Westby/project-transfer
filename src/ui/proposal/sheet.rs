//! What paired computers proposed, for this computer's user to accept or
//! reject (`proposals`): one proposal at a time, oldest first, in a sheet
//! nobody here asked for. It never covers a sheet that is open: it waits
//! behind it, and a notice says so. The core chimes as one comes
//! (`core::alerts`), since a window that is minimized draws nothing.
//!
//! Nothing slides under the keyboard or the pointer: every control of the
//! sheet goes by the proposal's id, so one that takes another's place
//! inherits no focus; one that goes while it shows, other than by its
//! user's decision, is said to have gone, also when their decision came
//! too late, and the next shows only once they go on; and an Accept takes
//! nothing until what it accepts has shown for a second while the window
//! is in front (`accept`).

use super::super::{App, dialogs, focus, rows, sheets, tips, widgets};
use super::accept::{Stop, accept, pressed};
use super::item::{self, Asked};
use super::seen::{After, Showing};
use super::words::{Went, intro, just_done, reply_field, title, waiting_notice, went};
use crate::core::{Action, UiState};
use crate::proposals::ended::How;
use crate::proposals::{Decide, Decision, ProposalId, Received};
use egui::{Id, Ui};

const SHEET: &str = "proposal";
const WIDTH: f32 = 640.0;

/// In a window lower than this, as it is unless someone makes it larger,
/// the introduction scrolls with the items: fixed over them, it leaves less
/// than a short one takes with its buttons.
const LOW: f32 = 800.0;

/// And lower than this, what was decided last shows beside the sheet's
/// buttons, not over the items.
const LOWEST: f32 = 600.0;

impl App {
    /// Drawn after every other sheet: what another computer started.
    pub(in crate::ui) fn proposals(&mut self, ui: &mut Ui, s: &UiState) {
        let seen = &mut self.view.proposals;
        seen.keep(&s.proposals);
        // Accept's second runs only while the sheet can be seen: a click
        // that brings the window to the front lands on nothing.
        let in_front = dialogs::in_front(ui) && s.approvals.is_empty();
        if !in_front {
            seen.unshown();
        }
        let gone = |w: &mut Showing| !s.proposals.iter().any(|p| p.id == w.id);
        if let Some(was) = seen.showing.take_if(gone) {
            // Decided here, it is no news. Gone any other way, or before
            // a decision here reached it, the sheet says so.
            let ended = s.proposals_ended.iter().rfind(|e| e.id == was.id);
            if !ended.is_some_and(|e| e.how == How::Decided) {
                seen.went = Some(was);
            }
        }
        // Nothing of ours is drawn yet this frame: any sheet is another.
        let others = !s.approvals.is_empty() || sheets::others_drawn(ui.ctx(), Id::unique(SHEET));
        // The one it shows stays until it is decided or goes.
        let shown_now = seen.showing.as_ref().map(|w| w.id);
        let first = s
            .proposals
            .iter()
            .find(|p| Some(p.id) == shown_now && !seen.later.contains(&p.id))
            .or_else(|| s.proposals.iter().find(|p| !seen.later.contains(&p.id)));
        if let Some(was) = seen.went.clone()
            && !others
        {
            seen.unshown();
            let w = Went {
                from: &was.from_name,
                ended: s.proposals_ended.iter().rfind(|e| e.id == was.id),
                more: first.is_some(),
                again: first.is_some_and(|p| p.from == was.from),
            };
            if went(ui, &w) {
                seen.went = None;
            }
            return;
        }
        let Some(p) = first.filter(|_| !others) else {
            seen.showing = None;
            seen.unshown();
            if let Some(p) = first {
                waiting_notice(ui, p);
            }
            return;
        };
        seen.showing = Some(Showing {
            id: p.id,
            from: p.from,
            from_name: p.from_name.clone(),
        });
        self.proposal_sheet(ui, s, p, in_front);
    }

    fn proposal_sheet(&mut self, ui: &mut Ui, s: &UiState, p: &Received, in_front: bool) {
        let seen = &mut self.view.proposals;
        let mut reply = seen.reply.get(&p.id).cloned().unwrap_or_default();
        let waiting = p.items.iter().filter(|i| i.state.waiting()).count();
        seen.moved_on(p, |at| item::about(s, &p.items[at]));
        let now = ui.input(|i| i.time);
        let height = ui.ctx().content_rect().height();
        let (low, lowest) = (height < LOW, height < LOWEST);
        let done = seen.said.as_ref().filter(|(id, _)| *id == p.id);
        let done = done.map(|(_, words)| words.clone());
        // A sheet of its own for each proposal, so every control in it
        // goes by the proposal, and one that takes another's place opens
        // anew, with the keyboard on its title and none of the other's.
        let r = dialogs::sheet(ui, (SHEET, p.id), WIDTH, true, |ui| {
            dialogs::sheet_title_unasked(ui, &title(p, s));
            ui.push_id(p.id, |ui| {
                if !low {
                    intro(ui, s, p);
                }
                if let Some(words) = done.as_ref().filter(|_| !lowest) {
                    just_done(ui, words);
                }
                let body = dialogs::sheet_body(ui, |ui| {
                    if low {
                        intro(ui, s, p);
                    }
                    // Counted by themselves, whatever comes to show over them.
                    focus::keep(ui, "items", |ui| {
                        ui.add_space(4.0);
                        ui.separator();
                        let asked = Asked {
                            s,
                            of: p,
                            id: p.id,
                            from: p.from,
                            from_name: &p.from_name,
                            own_buttons: waiting > 1,
                            now,
                            in_front,
                        };
                        let batch = super::batch::show(ui, &asked, seen);
                        reply_field(ui, &p.from_name, &mut reply);
                        ui.add_space(12.0);
                        let waits = p.items.iter().filter(|i| i.state.waiting());
                        let deleting = waits.clone().find_map(|i| item::deletes(s, i));
                        let push = { waits }.any(|i| i.what == crate::proposals::What::PushFiles);
                        if let Some(words) = batch.over_all() {
                            widgets::muted(ui, &words);
                        }
                        let missing = batch.missing.clone();
                        let last = accept_all(ui, &batch.stops, deleting, push, missing);
                        // The last one waiting has its Accept down here.
                        let end = (waiting == 1).then_some(ui.min_rect().bottom());
                        batch.show_open(ui, end);
                        (batch.picked, last, batch.folded)
                    })
                });
                ui.add_space(12.0);
                let (picked, last, folded) = body;
                let where_it_is = |ui: &mut Ui| match (&done, last.below) {
                    (Some(words), _) if lowest => just_done(ui, words),
                    (_, Some(words)) => {
                        widgets::small_muted(ui, format!("{words} is at the end."));
                    }
                    _ => {}
                };
                let buttons = |ui: &mut Ui| bottom_row(ui, waiting, folded.as_deref());
                let bottom = dialogs::status_row(ui, where_it_is, buttons);
                ((picked, last.pressed), bottom)
            })
            .inner
        });
        seen.reply.insert(p.id, reply.clone());
        let ((picked, all), bottom) = r.inner;
        let items = match (picked, all, bottom) {
            (Some(one), _, _) => {
                seen.after = Some(After::new(p, Some(one.0)));
                vec![one]
            }
            (None, true, _) => {
                seen.after = Some(After::new(p, None));
                everything(p, s, seen, true)
            }
            (None, false, Some(Bottom::Reject)) => everything(p, s, seen, false),
            (None, false, Some(Bottom::Later)) => return self.put_off(p.id),
            (None, false, None) if r.dismissed => return self.put_off(p.id),
            (None, false, None) => return,
        };
        self.backend.act(Action::Proposal(Decide {
            from: p.from,
            id: p.id,
            items,
            reply,
        }));
    }

    fn put_off(&mut self, id: ProposalId) {
        self.view.proposals.later.insert(id);
    }

    /// In the strip at the bottom while proposals were put off: shows them
    /// again.
    pub(in crate::ui) fn proposals_button(&mut self, ui: &mut Ui, s: &UiState) {
        let later = &self.view.proposals.later;
        let text = match s.proposals.iter().filter(|p| later.contains(&p.id)).count() {
            // What comes after it keeps its id, and with it the keyboard.
            0 => return ui.skip_ahead_auto_ids(1),
            1 => "Review proposed commands".to_string(),
            n => format!("Review proposed commands ({n} proposals)"),
        };
        if ui.button(text).clicked() {
            self.view.proposals.later.clear();
        }
    }
}

/// The button that accepts all there is.
struct Last {
    pressed: bool,
    /// What it says while it is out of sight.
    below: Option<&'static str>,
}

/// After every item and the reply, so that the pointer and the keyboard
/// pass every item on the way to it: Accept, for the one item that waits,
/// or Accept all.
/// `deleting` is what it says when that one item deletes something, and
/// `missing` why not all can be accepted, which stands above it.
fn accept_all(
    ui: &mut Ui,
    stops: &[Option<Stop>],
    deleting: Option<&'static str>,
    push: bool,
    missing: Option<String>,
) -> Last {
    let cannot = stops.iter().flatten().find_map(|s| match s {
        Stop::Cannot(why) => Some(why.clone()),
        Stop::Settling | Stop::Later(_) => None,
    });
    let settling = stops.contains(&Some(Stop::Settling));
    let words = match stops.len() {
        1 if push => "Allow Push files",
        1 => deleting.unwrap_or("Accept"),
        _ if deleting.is_some() && push => "Accept all including deletions and Push files",
        _ if push => "Accept all including Push files",
        _ if deleting.is_some() => "Accept all including deletions",
        _ => "Accept all",
    };
    let stop = match (missing.or(cannot), settling) {
        (Some(why), _) => Some(Stop::Cannot(why)),
        (None, true) => Some(Stop::Settling),
        (None, false) => None,
    };
    let height = ui.spacing().interact_size.y + 4.0;
    let add = |ui: &mut Ui| accept(ui, words, words, true, stop.as_ref());
    let r = rows::at_right(ui, "accept all", height, add);
    let shows = ui
        .clip_rect()
        .y_range()
        .contains(r.response.rect.center().y);
    let brief = if stops.len() == 1 {
        words
    } else {
        "Accept all"
    };
    Last {
        pressed: r.inner,
        below: (!shows).then_some(brief),
    }
}

enum Bottom {
    Later,
    Reject,
}

/// What stays on the window while the items scroll: nothing that accepts.
/// `folded` says why the last item waiting can't be rejected out of sight.
fn bottom_row(ui: &mut Ui, waiting: usize, folded: Option<&str>) -> Option<Bottom> {
    if ui.button("Decide later").clicked() {
        return Some(Bottom::Later);
    }
    let reject = match waiting {
        1 => "Reject",
        _ => "Reject all",
    };
    let on = waiting > 1 || folded.is_none();
    let reject = ui.add_enabled(on, egui::Button::new(reject));
    let reject = match folded {
        Some(why) if !on => tips::off(reject, why),
        _ => reject,
    };
    if pressed(&reject) {
        return Some(Bottom::Reject);
    }
    None
}

/// Each item still waiting, accepted as the sheet shows it or rejected.
fn everything(
    p: &Received,
    s: &UiState,
    seen: &super::Seen,
    accept: bool,
) -> Vec<(usize, Decision)> {
    let waiting = p
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| i.state.waiting());
    let decide = |(at, _)| {
        let d = match accept {
            true => seen.decision(p, at, s),
            false => Decision::Reject,
        };
        (at, d)
    };
    waiting.map(decide).collect()
}
