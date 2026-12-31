//! All continuous pushes and pulls that are on, each with all of its words:
//! where there are more than the bar over the window has lines for, or a
//! small window cuts what it says short.

use super::continuous_line::{MARK, counts, mark, stop};
use super::continuous_words as words;
use super::theme::Palette;
use super::{App, Sheet, dialogs, focus, held, rows, said, sheets, widgets};
use crate::core::{Ongoing, UiState};
use egui::{Button, Id, Label, RichText, Ui};
use std::time::Instant;
use uuid::Uuid;

impl App {
    pub(super) fn all_continuous_sheet(&mut self, ui: &Ui, s: &UiState) {
        let r = dialogs::sheet(ui, "continuous transfers", 560.0, true, |ui| {
            dialogs::sheet_title(ui, "Continuous transfers");
            let list = |ui: &mut Ui| dialogs::sheet_body(ui, |ui| self.all_continuous(ui, s));
            let (shown, lost) = focus::watch(ui, "all of them", list);
            ui.add_space(12.0);
            let buttons = |ui: &mut Ui| {
                let any = !s.continuous.is_empty();
                let all = held::button(ui, any, Button::new("Stop all"));
                let all = said::named(all, "Stop all continuous transfers");
                (all.clicked(), widgets::primary(ui, "Close"))
            };
            let (all, close) = dialogs::right_row(ui, buttons).inner;
            if all {
                s.continuous.iter().for_each(|on| self.act(stop(on)));
            }
            // At the first one's Open, what that says would lie over the
            // next one.
            sheets::starts_at(ui.ctx(), close.id);
            // It was on the Stop of one that is off now.
            if lost {
                close.request_focus();
            }
            // The buttons move up as well.
            let id = Id::unique("what moved in the list of continuous transfers");
            let lines = &mut self.view.continuous.all;
            lines.show(ui, shown);
            lines.settle(ui, id, ui.min_rect());
            close.clicked()
        });
        // Open leads to a project, under no sheet.
        if (r.dismissed || r.inner) && self.view.sheet == Sheet::AllContinuous {
            self.view.sheet = Sheet::None;
        }
    }

    /// Returns how tall each one is: what is in the way of one takes a line
    /// more, and all below it moves down.
    fn all_continuous(&mut self, ui: &mut Ui, s: &UiState) -> Vec<(Uuid, i32)> {
        if s.continuous.is_empty() {
            widgets::muted(ui, "None is on any more.");
        }
        let mut shown = Vec::new();
        for (i, on) in s.continuous.iter().enumerate() {
            if i > 0 {
                ui.add_space(10.0);
            }
            let top = ui.cursor().top();
            focus::keep(ui, on.id, |ui| self.one_continuous(ui, s, on));
            shown.push((on.id, (ui.cursor().top() - top).round() as i32));
        }
        shown
    }

    fn one_continuous(&mut self, ui: &mut Ui, s: &UiState, on: &Ongoing) {
        let pal = Palette::of(ui.ctx());
        let now = words::said(s, on, Instant::now());
        let row = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            mark(ui, on.needs_a_look(), true);
            ui.vertical(|ui| {
                ui.add(Label::new(now.what).wrap());
                if let Some(trouble) = now.trouble {
                    let trouble = RichText::new(trouble).color(pal.changed);
                    ui.add(Label::new(trouble).wrap());
                }
                if let Some(goes) = now.goes {
                    widgets::muted(ui, goes);
                }
            });
        });
        counts(ui, on, row.response.rect);
        rows::text(ui, |ui| {
            ui.add_space(MARK);
            if self.continuous_links(ui, s, on).clicked() {
                self.view.sheet = Sheet::None;
            }
        });
    }
}
