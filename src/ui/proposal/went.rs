//! The sheet that says that the proposal it showed went, and how.

use super::super::theme::Palette;
use super::super::{dialogs, said, widgets};
use crate::proposals::ended::{Ended, How};
use egui::{Label, RichText, Ui};

/// What the sheet says of a proposal that went while it showed.
pub struct Went<'a> {
    pub from: &'a str,
    /// How it ended, as the core says.
    pub ended: Option<&'a Ended>,
    /// Another proposal waits after it.
    pub more: bool,
    /// The one after it is from the same computer, which proposed again.
    pub again: bool,
}

/// Why it went, and what became of a decision that came too late.
pub fn went_said(w: &Went) -> String {
    let from = w.from;
    let how = w.ended.map(|e| e.how);
    if w.ended.is_some_and(|e| e.too_late) {
        let first = match (how.unwrap_or(How::Unpaired), w.again) {
            (How::Withdrawn, true) => format!("{from} took it back and proposed again"),
            (How::Withdrawn, false) => format!("{from} took it back"),
            (How::TurnedAway, _) => "Proposals were turned off".to_string(),
            _ => format!("{from} was unpaired"),
        };
        let look = match w.more {
            true => " Read the next one before you decide: it may not be the same.",
            false => "",
        };
        return format!(
            "{first} before your decision reached it, so nothing you decided was saved.{look}"
        );
    }
    let first = match how {
        Some(How::Withdrawn) => format!("{from} took it back while it showed here"),
        Some(How::TurnedAway) => "It was turned away when proposals were turned off".to_string(),
        Some(How::Unpaired) => format!("{from} no longer pairs with this computer"),
        // The core keeps word of the last few only.
        Some(How::Decided) | None => format!(
            "{from} took it back, or no longer pairs with this computer, while it showed here"
        ),
    };
    format!(
        "{first}, so nothing of it waits for you now. What you accepted of it stays as you \
         accepted it."
    )
}

/// The proposal the sheet showed went other than by this computer's
/// user's decision: it says so, and the next one shows only once they go
/// on. Whether they did. What it says is live: a decision that comes too
/// late is heard of after the proposal went.
pub fn went(ui: &Ui, w: &Went) -> bool {
    let go_on = match w.more {
        true => "Show the next proposal",
        false => "Close",
    };
    let r = dialogs::sheet(ui, "proposal went", 440.0, true, |ui| {
        let title = format!("{}'s proposal no longer waits", w.from);
        dialogs::sheet_title_unasked(ui, &title);
        let ink = Palette::of(ui.ctx()).ink;
        let r = ui.add(Label::new(RichText::new(went_said(w)).color(ink)).wrap());
        said::polite(ui, &r);
        ui.add_space(12.0);
        dialogs::right_row(ui, |ui| widgets::primary(ui, go_on).clicked()).inner
    });
    r.inner || r.dismissed
}
