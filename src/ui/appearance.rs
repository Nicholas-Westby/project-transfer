//! Settings' Appearance part: the theme, the text size and how wide the
//! project list is. Each applies the moment it's picked, without Save.

use super::settings::{self, Item};
use super::{App, arrows, theme_picker, tour, widgets};
use crate::core::{Action, UiState};
use crate::model::{ListWidth, TextSize};
use egui::{Rect, Ui};
use std::mem::discriminant;

/// The text sizes offered, in percent. The zoom keys reach the others.
const SIZES: [u16; 4] = [100, 125, 150, 200];

/// The longer of the names before the two rows of choices.
const LIST_WIDTH: &str = "Project list width";

/// Choices after their `name`, in line with those of the other row. Returns
/// the place of them all.
fn named_row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) -> Rect {
    let column = widgets::text_width(ui, LIST_WIDTH) + 8.0;
    arrows::row(ui, |ui| {
        let name = widgets::muted(ui, name);
        ui.add_space(column - name.rect.width());
        add(ui);
        ui.min_rect()
    })
}

impl App {
    /// Those of its settings that are in `view`.
    pub(super) fn appearance(&mut self, ui: &mut Ui, s: &UiState, view: &[Item]) {
        let shown = [Item::Theme, Item::TextSize, Item::ListWidth].map(|i| view.contains(&i));
        let [theme, size, width] = shown;
        if !shown.contains(&true) {
            return;
        }
        settings::section(ui, "Appearance");
        let mut look = Rect::NOTHING;
        if theme {
            look = self.themes(ui, s);
        }
        if size {
            if theme {
                ui.add_space(8.0);
            }
            look |= self.text_sizes(ui, s);
        }
        tour::mark_at(ui, tour::Target::Look, look);
        if width {
            if theme || size {
                ui.add_space(2.0);
            }
            self.list_widths(ui, s);
        }
    }

    fn themes(&mut self, ui: &mut Ui, s: &UiState) -> Rect {
        // Across the whole sheet: the cards take all the room there is.
        let themes = ui.scope(|ui| {
            widgets::muted(ui, "Theme");
            if let Some(choice) = theme_picker::show(ui, s.me.theme) {
                self.act(Action::SetTheme(choice));
            }
        });
        themes.response.rect
    }

    fn text_sizes(&mut self, ui: &mut Ui, s: &UiState) -> Rect {
        named_row(ui, "Text size", |ui| {
            for percent in SIZES {
                let on = s.me.text_size == TextSize(percent);
                if super::marks::choice(ui, on, format!("{percent}%")).clicked() && !on {
                    self.act(Action::SetTextSize(TextSize(percent)));
                }
            }
        })
    }

    fn list_widths(&mut self, ui: &mut Ui, s: &UiState) {
        let now = self.width_setting(s);
        // A list made resizable starts from the width it has, so nothing
        // moves until its edge is dragged.
        let widths = [
            (ListWidth::Small, "Small"),
            (ListWidth::Medium, "Medium"),
            (ListWidth::FitContent, "Fit content"),
            (ListWidth::Resizable(self.view.list_shown), "Resizable"),
        ];
        named_row(ui, LIST_WIDTH, |ui| {
            for (width, label) in widths {
                let on = discriminant(&now) == discriminant(&width);
                if super::marks::choice(ui, on, label).clicked() && !on {
                    self.ask_width(width);
                }
            }
        });
        if matches!(now, ListWidth::Resizable(_)) {
            widgets::small_muted(
                ui,
                "Drag the list's right edge to change its width, or reach it with Tab and use \
                 the arrow keys. A double-click or Enter on the edge fits the names.",
            );
        }
    }
}
