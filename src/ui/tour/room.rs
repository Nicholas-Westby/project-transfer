//! What the window makes room for while a tour of it is open.

use super::session::Session;
use super::{Target, Topic, Tours, frame};
use egui::{Context, Rect, Ui};

impl Tours {
    // At high zoom keep the two-row bar only for the steps that point
    // into it. That leaves room to show the whole of the others.
    pub fn show_bar(&self, ui: &Ui) -> bool {
        use Target::{Help, Peer, Settings};
        ui.ctx().content_rect().height() >= 390.
            || matches!(frame(ui).wanted, None | Some(Peer | Settings | Help))
    }

    /// Show the full transfer bar while Help finds its controls and
    /// throughout the tour, even if a check brings in file cards meanwhile.
    pub fn transfers(&self) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|w| w.topic == Topic::Transfers)
            || self
                .of_window()
                .is_some_and(|s| s.topic == Some(Topic::Transfers))
    }

    pub fn show_list(&self, ui: &Ui) -> bool {
        let of_project = |s: &Session| s.started && s.topic != Some(Topic::Projects);
        ui.ctx().content_rect().width() >= 610. || !self.of_window().is_some_and(of_project)
    }

    /// What is left of `rect` for the window over the player's strip.
    pub fn room(&self, ui: &Ui, rect: Rect) -> Rect {
        let Some(s) = self.of_window() else {
            return rect;
        };
        let end = s.stage(ui.ctx()).view.bottom();
        rect.with_max_y(end.min(rect.bottom()).max(rect.top() + 70.))
    }

    /// What the tour that is open points at, and the strip its player and
    /// its guide have.
    pub fn shows(&self, ctx: &Context) -> Option<[Rect; 2]> {
        let s = self.session.as_ref().filter(|s| s.started)?;
        Some([s.lit?, s.stage(ctx).strip])
    }
}
