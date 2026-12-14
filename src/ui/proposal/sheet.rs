//! What paired computers proposed, for this computer's user to accept or
//! reject (`proposals`): one proposal at a time, oldest first, in a sheet
//! nobody here asked for. It never covers a sheet that is open: it waits
//! behind it, and a notice says so. A proposal chimes once, as it comes,
//! and asks for attention when the window is in the background.
//!
//! Nothing slides under the keyboard or the pointer: every control of the
//! sheet goes by the proposal's id, so one that takes another's place
//! inherits no focus; one that goes while it shows, other than by its
//! user's decision, is said to have gone, also when their decision came
//! too late, and the next shows only once they go on; and an Accept takes
//! nothing until what it accepts has shown for a second while the window
//! is in front (`accept`).

use super::super::{App, dialogs, rows, said, sheets, widgets};
use super::accept::{Stop, accept};
use super::item::{self, Asked};
use super::seen::Showing;
use super::words::{Went, intro, reply_field, title, waiting_notice, went};
use crate::core::{Action, UiState};
use crate::proposals::ended::How;
use crate::proposals::{Decide, Decision, ProposalId, Received, shown};
use egui::{Id, Ui, UserAttentionType, ViewportCommand};

const SHEET: &str = "proposal";
const WIDTH: f32 = 640.0;

impl App {
    /// Drawn after every other sheet: what another computer started.
    pub(in crate::ui) fn proposals(&mut self, ui: &mut Ui, s: &UiState) {
        let seen = &mut self.view.proposals;
        seen.keep(&s.proposals);
        // One that came while the app ran, not one kept from before it
        // started: once, however many came at once.
        let new: Vec<ProposalId> = s
            .proposals
            .iter()
            .filter(|p| p.arrived_now && !seen.chimed.contains(&p.id))
            .map(|p| p.id)
            .collect();
        if !new.is_empty() {
            seen.chimed.extend(new);
            self.backend.act(Action::Chime);
            if !ui.input(|i| i.focused) {
                let ask = ViewportCommand::RequestUserAttention(UserAttentionType::Informational);
                ui.ctx().send_viewport_cmd(ask);
            }
        }
        // Accept's second runs only while the sheet can be seen: a click
        // that brings the window to the front lands on nothing.
        let in_front = in_front(ui);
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
        let others = sheets::others_drawn(ui.ctx(), Id::unique(SHEET));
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
        // A sheet of its own for each proposal, so every control in it
        // goes by the proposal, and one that takes another's place opens
        // anew, with the keyboard on its title and none of the other's.
        let r = dialogs::sheet(ui, (SHEET, p.id), WIDTH, true, |ui| {
            dialogs::sheet_title_unasked(ui, &title(p, s));
            ui.push_id(p.id, |ui| {
                intro(ui, s, p);
                if let Some((_, said_now)) = seen.said.as_ref().filter(|(id, _)| *id == p.id) {
                    let r = widgets::small_muted(ui, said_now);
                    said::polite(ui, &r);
                }
                let body = dialogs::sheet_body(ui, |ui| {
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
                    let mut picked = None;
                    let mut stops = Vec::new();
                    for (at, item) in p.items.iter().enumerate() {
                        let card = ui.push_id(at, |ui| item::card(ui, &asked, seen, at, item));
                        let card = card.inner;
                        if let Some(d) = card.decided {
                            picked = Some((at, d));
                        }
                        if item.state.waiting() {
                            stops.push(card.stop);
                        }
                    }
                    seen.focus = None;
                    reply_field(ui, &p.from_name, &mut reply);
                    ui.add_space(12.0);
                    let waits = p.items.iter().filter(|i| i.state.waiting());
                    let deleting = waits.clone().find_map(|i| item::deletes(s, i));
                    let push = { waits }.any(|i| i.what == crate::proposals::What::PushFiles);
                    (picked, accept_all(ui, &stops, deleting, push))
                });
                ui.add_space(12.0);
                let bottom = dialogs::right_row(ui, |ui| bottom_row(ui, waiting)).inner;
                (body, bottom)
            })
            .inner
        });
        seen.reply.insert(p.id, reply.clone());
        let ((picked, all), bottom) = r.inner;
        let items = match (picked, all, bottom) {
            (Some(one), _, _) => {
                seen.after = Some((p.id, one.0));
                vec![one]
            }
            (None, true, _) => everything(p, s, true),
            (None, false, Some(Bottom::Reject)) => everything(p, s, false),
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
            0 => return,
            1 => "Review proposed commands".to_string(),
            n => format!("Review proposed commands ({n} proposals)"),
        };
        if ui.button(text).clicked() {
            self.view.proposals.later.clear();
        }
    }
}

/// Whether the window is in front, where its user can see the sheet:
/// focused, and neither minimized nor covered.
fn in_front(ui: &Ui) -> bool {
    ui.input(|i| {
        let v = i.viewport();
        i.focused && v.minimized != Some(true) && v.occluded != Some(true)
    })
}

/// After every item and the reply, so that the pointer and the keyboard
/// pass every item on the way to it: Accept, for the one item that waits,
/// or Accept all. Whether it was pressed.
/// `deleting` is what it says when that one item deletes something.
fn accept_all(
    ui: &mut Ui,
    stops: &[Option<Stop>],
    deleting: Option<&'static str>,
    push: bool,
) -> bool {
    let cannot = stops.iter().flatten().find_map(|s| match s {
        Stop::Cannot(why) => Some(why.clone()),
        Stop::Settling | Stop::Later(_) => None,
    });
    let settling = stops.contains(&Some(Stop::Settling));
    let (words, cannot) = match stops.len() {
        1 if push => ("Allow Push files", cannot),
        1 => (deleting.unwrap_or("Accept"), cannot),
        _ => (
            if deleting.is_some() && push {
                "Accept all including deletions and Push files"
            } else if push {
                "Accept all including Push files"
            } else if deleting.is_some() {
                "Accept all including deletions"
            } else {
                "Accept all"
            },
            cannot.map(|_| {
                "Some of these can't be accepted as they are. Decide each on its own.".to_string()
            }),
        ),
    };
    let stop = match (cannot, settling) {
        (Some(why), _) => Some(Stop::Cannot(why)),
        (None, true) => Some(Stop::Settling),
        (None, false) => None,
    };
    let height = ui.spacing().interact_size.y + 4.0;
    let add = |ui: &mut Ui| accept(ui, words, words, true, stop.as_ref());
    rows::at_right(ui, "accept all", height, add).inner
}

enum Bottom {
    Later,
    Reject,
}

/// What stays on the window while the items scroll: nothing that accepts.
fn bottom_row(ui: &mut Ui, waiting: usize) -> Option<Bottom> {
    if ui.button("Decide later").clicked() {
        return Some(Bottom::Later);
    }
    let reject = match waiting {
        1 => "Reject",
        _ => "Reject all",
    };
    if ui.button(reject).clicked() {
        return Some(Bottom::Reject);
    }
    None
}

/// Each item still waiting, accepted as the sheet shows it or rejected.
fn everything(p: &Received, s: &UiState, accept: bool) -> Vec<(usize, Decision)> {
    let waiting = p
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| i.state.waiting());
    let decide = |(at, _)| {
        let d = match accept {
            true => {
                let shown = shown(p, at, &s.projects, &s.me.input_types);
                Decision::Accept {
                    shown: shown.map(|s| s.hash).unwrap_or_default(),
                }
            }
            false => Decision::Reject,
        };
        (at, d)
    };
    waiting.map(decide).collect()
}
