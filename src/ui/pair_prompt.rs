//! Another computer's request to pair: what to allow it, how long the
//! request waits, and what happens once it is answered.

use super::pairing::{allow_boxes, code, offer_text, request_text};
use super::theme::Palette;
use super::{App, dialogs, pair_again, pair_time, remote_box, said, widgets};
use crate::core::{Action, PairPromptView, PromptState, UiState};
use crate::model::Permissions;
use egui::{RichText, Ui};

impl App {
    pub(super) fn pair_prompt(&mut self, ui: &mut Ui, s: &UiState, p: &PairPromptView) {
        if p.state != PromptState::Asking {
            return self.pair_prompt_after(ui, p);
        }
        let again = pair_again::due(s, p.from_id);
        let mut allows = match (self.view.prompt_allows, again) {
            (Some((id, a)), _) if id == p.from_id => a,
            // What this computer's user had ticked, whatever was asked.
            (_, Some(before)) => before.peer.allows,
            // Overwriting this computer's files is opted into here, whatever was asked.
            _ => Permissions {
                may_push_to_me: false,
                may_pull_from_me: p.requested.may_pull_from_me,
            },
        };
        let name = &p.from_name;
        let mut more = None;
        let r = dialogs::sheet(ui, "pair_prompt", 560.0, false, |ui| {
            let title = match again {
                Some(_) => format!("{name} wants to pair again"),
                None => format!("{name} wants to pair"),
            };
            dialogs::sheet_title_unasked(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                code(ui, &p.code);
                if let Some(before) = again {
                    let why = pair_again::reason(&before.peer.name);
                    let (code, boxes) = (pair_again::BY_THE_CODE, pair_again::AS_BEFORE);
                    widgets::muted(ui, format!("{why} {code} {boxes}"));
                    ui.add_space(10.0);
                }
                widgets::section(ui, &format!("What this computer allows {name}"));
                widgets::muted(ui, request_text(name, p.requested));
                ui.add_space(4.0);
                allow_boxes(ui, name, &mut allows);
                if let Some(caution) =
                    again.and_then(|b| remote_box::permission_caution(s, b, allows))
                {
                    widgets::caution(ui, &caution);
                }
                widgets::small_muted(ui, offer_text(name, p.offered));
                more = pair_time::line(ui, "This request", p.answer_by_ms);
            });
            ui.add_space(12.0);
            dialogs::right_row(ui, |ui| {
                if ui.button("Decline").clicked() {
                    return Some(false);
                }
                if widgets::primary(ui, "Pair").clicked() {
                    return Some(true);
                }
                None
            })
            .inner
        });
        self.view.prompt_allows = Some((p.from_id, allows));
        if let Some(more) = more {
            self.act(more);
        }
        match r.inner {
            Some(true) => self.act(Action::AnswerPair(Some(allows))),
            Some(false) => self.act(Action::AnswerPair(None)),
            None => {}
        }
    }

    /// The incoming pairing once this computer's user has accepted.
    fn pair_prompt_after(&mut self, ui: &mut Ui, p: &PairPromptView) {
        let name = &p.from_name;
        let waiting = p.state == PromptState::Waiting;
        let r = dialogs::sheet(ui, "pair_prompt", 460.0, !waiting, |ui| {
            let pal = Palette::of(ui.ctx());
            match &p.state {
                PromptState::Done => {
                    dialogs::sheet_title(ui, &format!("Paired with {name}"));
                    ui.label(RichText::new("Both computers confirmed the code.").color(pal.ink));
                }
                PromptState::Failed(why) => {
                    dialogs::sheet_title(ui, "Pairing didn't finish");
                    widgets::error_text(ui, why);
                }
                _ => {
                    dialogs::sheet_title(ui, &format!("Pairing with {name}"));
                    code(ui, &p.code);
                    ui.horizontal(|ui| {
                        said::busy(ui);
                        widgets::muted(ui, format!("Waiting for {name} to confirm the code."));
                    });
                }
            }
            ui.add_space(12.0);
            dialogs::right_row(ui, |ui| {
                if waiting {
                    ui.button("Cancel pairing").clicked()
                } else {
                    widgets::primary(ui, "Done").clicked()
                }
            })
            .inner
        });
        if r.inner || r.dismissed {
            self.act(Action::DismissPairPrompt);
        }
    }
}
