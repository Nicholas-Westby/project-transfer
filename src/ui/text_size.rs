//! Text size: the zoom the settings keep. It applies at start and when
//! Settings changes it, and what the zoom keys leave is kept in turn, so
//! the next start has the size the last one ended with.

use super::App;
use crate::core::{Action, UiState};
use crate::model::TextSize;
use egui::Context;

/// The size the settings had when last looked at, the one the window has,
/// and the sizes the zoom keys asked the settings for that they don't
/// have yet: keys pressed quickly ask again before the first is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Sizes {
    kept: TextSize,
    shown: TextSize,
    asked: Vec<TextSize>,
}

impl App {
    pub(super) fn keep_text_size(&mut self, ctx: &Context, s: &UiState) {
        let kept = s.me.text_size;
        let (shown, mut asked) = match self.view.text_size.take() {
            // The settings caught up with the zoom keys, or are on their
            // way: nothing to do.
            Some(seen) if seen.kept == kept || seen.shown == kept => (seen.shown, seen.asked),
            Some(seen) if seen.asked.contains(&kept) => {
                let on = seen.asked.iter().position(|a| *a == kept).unwrap_or(0);
                (seen.shown, seen.asked[on + 1..].to_vec())
            }
            // At start, or Settings chose another size. egui zooms from
            // the next pass, so the keys are looked at from then on.
            _ => {
                ctx.set_zoom_factor(kept.factor());
                self.view.text_size = Some(Sizes {
                    kept,
                    shown: kept,
                    asked: Vec::new(),
                });
                return;
            }
        };
        let now = TextSize::of(ctx.zoom_factor());
        if now != shown {
            // The zoom keys: what they leave is the size from now on.
            self.act(Action::SetTextSize(now));
            asked.push(now);
        }
        if kept == now {
            asked.clear();
        }
        self.view.text_size = Some(Sizes {
            kept,
            shown: now,
            asked,
        });
    }
}
