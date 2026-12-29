//! The question before a note, or all of them, are cleared.
use super::{Clear, Draft, Spot};
use crate::core::UiState;
use crate::scratchpad::Change;
use crate::ui::{App, said, widgets};
use egui::Ui;

impl Draft {
    /// Asks before `which` is cleared. What became of an earlier question
    /// says nothing of this one.
    pub(super) fn question(&mut self, which: Clear) {
        self.clearing = Some(which);
        self.next = Some(Spot::Keep);
        self.message = None;
    }

    pub(super) fn confirm_clear(&mut self, app: &App, ui: &mut Ui, s: &UiState, which: Clear) {
        let (question, keep, confirm, back, change) = match which {
            Clear::One => {
                let Some(entry) = &self.original else { return };
                let with = match entry.entry(s).map_or(0, |e| e.earlier.len()) {
                    0 => String::new(),
                    1 => " and its earlier version".to_owned(),
                    n => format!(" and its {n} earlier versions"),
                };
                (
                    format!(
                        "Clear this note{with} on this computer? Copies already sent stay on the other computer."
                    ),
                    "Keep note",
                    "Confirm clear",
                    Spot::Clear,
                    Change::Clear(entry.id, entry.now.number),
                )
            }
            Clear::All(shown) => (
                format!(
                    "Clear all {} notes on this computer? Copies on other computers stay. You can't undo this.",
                    shown.len()
                ),
                "Keep notes",
                "Confirm clear all",
                Spot::All,
                Change::ClearAll(shown),
            ),
        };
        let asked = widgets::caution(ui, &question);
        said::polite(ui, &asked);
        ui.horizontal_wrapped(|ui| {
            let keep = ui.button(keep);
            self.land(Spot::Keep, &keep);
            if keep.clicked() {
                self.clearing = None;
                self.next = Some(back);
            }
            // It comes up where the buttons before it were: the second half
            // of a double-click on Clear note must not land on it.
            let clear = ui.button(confirm);
            if clear.clicked() && !clear.double_clicked() && !clear.triple_clicked() {
                self.ask(app, change, back);
            }
        });
    }
}
