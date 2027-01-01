//! What waits in the inbox for its user's answer: requests and proposals
//! they put off with Decide later. A request goes on running out of time
//! there, and its row counts that down.

use super::{App, Sheet, focus, pair_time, said, widgets};
use crate::core::UiState;
use crate::remote_commands::{self, Between};
use egui::{Label, Ui};
use std::time::{Duration, Instant};

/// One request in the inbox.
struct Row<'a> {
    /// Who asks for what, in one sentence.
    text: &'a str,
    /// Which way files go, for a request that moves or compares some.
    between: Option<String>,
    left: Option<Duration>,
    /// What its button is called, after the word it shows.
    opens: &'a str,
}

impl App {
    /// The requests and proposals put off, each with what opens it again.
    /// `clears` says that Clear all is there, which takes none of them.
    pub(super) fn waits_for_answer(&mut self, ui: &mut Ui, s: &UiState, clears: bool) {
        widgets::section(ui, "Waiting for your answer");
        if clears {
            widgets::small_muted(ui, "Clear all leaves these here.");
        }
        ui.add_space(4.0);
        let mut opened = false;
        if let Some(p) = self.pair_waits(s) {
            let row = Row {
                text: &format!("{} asks to pair with this computer.", p.from_name),
                between: None,
                left: p.answer_by_ms.map(pair_time::left),
                opens: &format!("the pairing with {}", p.from_name),
            };
            if focus::keep(ui, "pairing", |ui| row.show(ui)) {
                self.view.pair_later = None;
                opened = true;
            }
        }
        for a in &s.approvals {
            if !self.view.later.contains(&a.id) {
                continue;
            }
            let (who, what) = (&a.computer, &a.command.label);
            let kind = remote_commands::builtin(&a.command);
            let between = kind.and_then(|kind| Between::of(kind, true));
            let row = Row {
                text: &format!("{who} requests “{what}” in “{}”.", a.name),
                between: between.map(|b| b.said(who)),
                left: Some(a.expires.saturating_duration_since(Instant::now())),
                opens: &format!("{what} for {who}"),
            };
            if focus::keep(ui, a.id, |ui| row.show(ui)) {
                self.view.later.remove(&a.id);
                opened = true;
            }
        }
        let put_off = self.put_off_count(s);
        if put_off > 0 {
            let text = match put_off {
                1 => "Review proposed changes".to_string(),
                n => format!("Review proposed changes ({n} proposals)"),
            };
            if focus::keep(ui, "proposals", |ui| ui.button(text)).clicked() {
                self.view.proposals.later.clear();
                opened = true;
            }
        }
        if opened {
            self.view.sheet = Sheet::None;
        }
        ui.add_space(10.0);
    }
}

impl Row<'_> {
    /// Returns whether its button was pressed.
    fn show(&self, ui: &mut Ui) -> bool {
        ui.add(Label::new(self.text).wrap());
        if let Some(between) = &self.between {
            widgets::small_muted(ui, between);
        }
        // The time after the button, which its digits would move.
        let row = ui.horizontal_wrapped(|ui| {
            let review = said::named(ui.button("Review"), &format!("Review {}", self.opens));
            if let Some(left) = self.left {
                widgets::small_muted(ui, format!("Expires in {}", pair_time::clock(left)));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
            review.clicked()
        });
        ui.add_space(6.0);
        row.inner
    }
}
