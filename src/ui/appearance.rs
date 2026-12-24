//! Settings' Appearance part: the theme, the text size and how wide the
//! project list is. Each applies the moment it's picked, without Save.

use super::{App, arrows, theme_picker, tour, widgets};
use crate::core::{Action, UiState};
use crate::model::{ListWidth, TextSize};
use egui::{Grid, Ui};
use std::mem::discriminant;

/// The text sizes offered, in percent. The zoom keys reach the others.
const SIZES: [u16; 4] = [100, 125, 150, 200];

impl App {
    pub(super) fn appearance(&mut self, ui: &mut Ui, s: &UiState) {
        widgets::next_section(ui, "Appearance");
        let now = self.width_setting(s);
        // A list made resizable starts from the width it has, so nothing
        // moves until its edge is dragged.
        let widths = [
            (ListWidth::Small, "Small"),
            (ListWidth::Medium, "Medium"),
            (ListWidth::FitContent, "Fit content"),
            (ListWidth::Resizable(self.view.list_shown), "Resizable"),
        ];
        // Across the whole sheet: the cards take all the room there is.
        let themes = ui.scope(|ui| {
            widgets::muted(ui, "Theme");
            if let Some(choice) = theme_picker::show(ui, s.me.theme) {
                self.act(Action::SetTheme(choice));
            }
        });
        ui.add_space(8.0);
        Grid::new("appearance")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                widgets::muted(ui, "Text size");
                let sizes = arrows::row(ui, |ui| {
                    for percent in SIZES {
                        let on = s.me.text_size == TextSize(percent);
                        if super::marks::choice(ui, on, format!("{percent}%")).clicked() && !on {
                            self.act(Action::SetTextSize(TextSize(percent)));
                        }
                    }
                    ui.min_rect()
                });
                let both = themes.response.rect.union(sizes);
                tour::mark_at(ui, tour::Target::Look, both);
                ui.end_row();
                widgets::muted(ui, "Project list width");
                arrows::row(ui, |ui| {
                    for (width, label) in widths {
                        let on = discriminant(&now) == discriminant(&width);
                        if super::marks::choice(ui, on, label).clicked() && !on {
                            self.ask_width(width);
                        }
                    }
                });
                ui.end_row();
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
