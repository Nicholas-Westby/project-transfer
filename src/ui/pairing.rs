//! Pairing: choosing what to grant, waiting with the code, and answering
//! another computer's request.

use super::theme::{Palette, semibold};
use super::tick_mark;
use super::widgets;
use super::{App, Sheet, dialogs};
use super::{pair_again, pair_time, remote_box, said};
use crate::core::{Action, OutgoingPairView, PairState, UiState};
use crate::discovery::Discovered;
use crate::model::Permissions;
use egui::{FontId, RichText, Ui};

pub const SAME_CODE: &str = "Check that both screens show the same code.";

/// The code, large, so two screens can be compared from a step away.
pub(super) fn code(ui: &mut Ui, code: &str) {
    let pal = Palette::of(ui.ctx());
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(code)
                .font(FontId::new(44.0, semibold()))
                .color(pal.ink),
        );
        widgets::muted(ui, SAME_CODE);
    });
    ui.add_space(10.0);
}

pub(super) fn allow_boxes(ui: &mut Ui, name: &str, p: &mut Permissions) {
    tick_mark::checkbox(
        ui,
        &mut p.may_push_to_me,
        format!("Let {name} push to this computer (overwrite this computer's files)"),
    );
    tick_mark::checkbox(
        ui,
        &mut p.may_pull_from_me,
        format!("Let {name} pull from this computer (read this computer's files)"),
    );
}

impl App {
    pub(super) fn pair_setup_sheet(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        target: Discovered,
        mut requested: Permissions,
        mut offered: Permissions,
        listed: bool,
    ) {
        let name = target.name.clone();
        let again = pair_again::due(s, target.id);
        let r = dialogs::sheet(ui, "pair_setup", 520.0, true, |ui| {
            let title = match again {
                Some(_) => format!("Pair with {name} again"),
                None => format!("Pair with {name}"),
            };
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                if let Some(p) = again {
                    let first = pair_again::update_first(&p.peer.name);
                    widgets::muted(ui, format!("{first} {}", pair_again::AS_BEFORE));
                    ui.add_space(6.0);
                }
                widgets::muted(
                    ui,
                    format!(
                        "Both computers will show the same 6-digit code. Check it here and on \
                         {name}. Nothing is saved until both of you confirm."
                    ),
                );
                ui.add_space(12.0);
                widgets::section(ui, "What this computer allows");
                allow_boxes(ui, &name, &mut offered);
                if let Some(caution) =
                    again.and_then(|p| remote_box::permission_caution(s, p, offered))
                {
                    widgets::caution(ui, &caution);
                }
                ui.add_space(10.0);
                widgets::section(ui, &format!("What you ask {name} to allow"));
                tick_mark::checkbox(
                    ui,
                    &mut requested.may_push_to_me,
                    format!("Let this computer push to {name}"),
                );
                tick_mark::checkbox(
                    ui,
                    &mut requested.may_pull_from_me,
                    format!("Let this computer pull from {name}"),
                );
                widgets::small_muted(
                    ui,
                    format!("{name} can change what it allows before accepting."),
                );
            });
            dialogs::button_row(ui, "Pair", false, true)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => {
                self.view.sheet = match listed {
                    true => Sheet::Computers,
                    false => Sheet::None,
                }
            }
            (_, Some(true)) => {
                self.act(Action::Pair {
                    target,
                    requested,
                    offered,
                });
                self.view.sheet = Sheet::None;
            }
            _ => {
                self.view.sheet = Sheet::PairSetup {
                    target,
                    requested,
                    offered,
                    listed,
                }
            }
        }
    }

    pub(super) fn pairing(&mut self, ui: &mut Ui, s: &UiState) {
        if let Some(prompt) = &s.pair_prompt {
            self.pair_prompt(ui, s, prompt);
        } else {
            self.view.prompt_allows = None;
            if let Some(out) = &s.pairing {
                self.pair_wait(ui, out);
            }
        }
    }

    fn pair_wait(&mut self, ui: &mut Ui, out: &OutgoingPairView) {
        let name = &out.target_name;
        let finished = matches!(out.state, PairState::Done | PairState::Failed(_));
        let mut more = None;
        let r = dialogs::sheet(ui, "pair_wait", 460.0, finished, |ui| {
            let title = match out.state {
                PairState::Connecting | PairState::Waiting => format!("Pairing with {name}"),
                PairState::Confirm => format!("Does {name} show this code?"),
                PairState::Done => format!("Paired with {name}"),
                PairState::Failed(_) => "Pairing didn't finish".to_string(),
            };
            dialogs::sheet_title(ui, &title);
            more = dialogs::sheet_body(ui, |ui| wait_body(ui, out));
            ui.add_space(12.0);
            dialogs::right_row(ui, |ui| {
                if out.state == PairState::Confirm {
                    if ui.button("Cancel").clicked() {
                        return Some(WaitAnswer::Confirm(false));
                    }
                    let same = widgets::primary(ui, "Codes match").clicked();
                    return same.then_some(WaitAnswer::Confirm(true));
                }
                let clicked = if finished {
                    widgets::primary(ui, "Done").clicked()
                } else {
                    ui.button("Stop waiting").clicked()
                };
                clicked.then_some(WaitAnswer::Close)
            })
            .inner
        });
        if let Some(more) = more {
            self.act(more);
        }
        match r.inner {
            Some(WaitAnswer::Confirm(yes)) => self.act(Action::ConfirmPairCode(yes)),
            Some(WaitAnswer::Close) => self.act(Action::DismissPairing),
            None if r.dismissed => self.act(Action::DismissPairing),
            None => {}
        }
    }
}

enum WaitAnswer {
    Confirm(bool),
    Close,
}

/// What shows between the title and the buttons while this computer pairs
/// with another. Returns what its user asks for there: more time.
fn wait_body(ui: &mut Ui, out: &OutgoingPairView) -> Option<Action> {
    let name = &out.target_name;
    match &out.state {
        PairState::Connecting => {
            ui.horizontal(|ui| {
                said::busy(ui);
                widgets::muted(ui, "Connecting…");
            });
        }
        PairState::Confirm => {
            if let Some(c) = &out.code {
                code(ui, c);
            }
            widgets::muted(ui, accepted_text(name, out.other_accepted));
            return pair_time::line(ui, "Pairing", out.answer_by_ms);
        }
        PairState::Waiting => {
            if let Some(c) = &out.code {
                code(ui, c);
            }
            ui.horizontal(|ui| {
                said::busy(ui);
                widgets::muted(ui, format!("Waiting for someone to accept on {name}."));
            });
        }
        PairState::Done => {
            let ink = Palette::of(ui.ctx()).ink;
            let next = "You can push and pull as soon as it shows online.";
            ui.label(RichText::new(next).color(ink));
        }
        PairState::Failed(why) => {
            widgets::error_text(ui, why);
        }
    }
    None
}

fn accepted_text(name: &str, accepted: bool) -> String {
    if accepted {
        format!("Someone on {name} accepted. Confirm the code to finish pairing.")
    } else {
        format!(
            "Compare it with the code on {name}. Nothing is saved until both computers confirm."
        )
    }
}

/// What the asking computer would like this one to allow it, in one sentence.
pub fn request_text(name: &str, requested: Permissions) -> String {
    match (requested.may_push_to_me, requested.may_pull_from_me) {
        (true, true) => format!("{name} asks to be allowed to push and pull."),
        (true, false) => format!("{name} asks to be allowed to push."),
        (false, true) => format!("{name} asks to be allowed to pull."),
        (false, false) => format!("{name} does not ask to push or pull."),
    }
}

/// What the asking computer allows this one, in one sentence.
pub fn offer_text(name: &str, offered: Permissions) -> String {
    match (offered.may_push_to_me, offered.may_pull_from_me) {
        (true, true) => {
            format!("In return, {name} lets this computer push to it and pull from it.")
        }
        (true, false) => {
            format!("In return, {name} lets this computer push to it, but not pull from it.")
        }
        (false, true) => {
            format!("In return, {name} lets this computer pull from it, but not push to it.")
        }
        (false, false) => format!("{name} does not let this computer push to it or pull from it."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_reads_as_one_sentence() {
        let pull_only = Permissions {
            may_push_to_me: false,
            may_pull_from_me: true,
        };
        assert_eq!(
            offer_text("Mini", pull_only),
            "In return, Mini lets this computer pull from it, but not push to it."
        );
    }
}
