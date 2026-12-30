//! The everyday pattern field comes first, independent of how many
//! built-ins are offered or which ones are checked.
use super::settings::{Draft, Item};
use super::{patterns, tick_mark, widgets};
use crate::core::UiState;
use crate::ignore_rules::DEFAULT_IGNORES;
use egui::{Grid, Ui};

pub(super) fn show(app: &super::App, ui: &mut Ui, s: &UiState, d: &mut Draft, view: &[Item]) {
    let shows = |item| view.contains(&item);
    let folders: Vec<&str> = s
        .projects
        .iter()
        .flat_map(|p| p.folders.iter().map(|f| f.name.as_str()))
        .collect();
    if shows(Item::Patterns) {
        own(app, ui, s, d, &folders);
    }
    if shows(Item::BuiltIn) {
        part(ui);
        widgets::section(ui, "Built-in patterns");
        let shown = DEFAULT_IGNORES.iter().copied();
        let shown = shown.filter(|p| !p.ends_with(".pt-tmp"));
        defaults(ui, shown, Some(&mut d.removed_defaults));
    }
    if shows(Item::Conditional) {
        match shows(Item::BuiltIn) {
            true => ui.add_space(10.0),
            false => part(ui),
        }
        super::project_ignores::defaults(ui, &mut d.ignores.list, &d.removed_defaults);
    }
    if shows(Item::Always) {
        part(ui);
        patterns::includes(ui, &mut d.always_include, &mut d.new_include, &folders);
        widgets::small_muted(
            ui,
            "Takes priority over both lists, except inside a folder that is left out.",
        );
    }
}

/// The patterns made here, and what helps in making one.
fn own(app: &super::App, ui: &mut Ui, s: &UiState, d: &mut Draft, folders: &[&str]) {
    widgets::small_muted(
        ui,
        "Applies to both copies of every project when you start a transfer. Use Project ignores for one project.",
    );
    ui.add_space(10.0);
    d.ignores.show(ui, folders, true);
    ui.add_space(4.0);
    let global = crate::ignore_rules::IgnoreSpec {
        patterns: DEFAULT_IGNORES
            .iter()
            .filter(|p| !d.removed_defaults.iter().any(|r| r == **p))
            .map(|p| p.to_string())
            .collect(),
        always_include: d.always_include.clone(),
        by_look: true,
        ..Default::default()
    };
    app.explain_editor(ui, s, &mut d.ignores, None, &global);
    patterns::guide(ui);
}

/// Sets a part off from the one above it, which a search may leave out.
fn part(ui: &mut Ui) {
    if ui.min_rect().height() > 0.0 {
        separate(ui);
    }
}

pub(super) fn separate(ui: &mut Ui) {
    ui.add_space(9.0);
    ui.separator();
    ui.add_space(8.0);
}

pub(super) fn defaults<'a>(
    ui: &mut Ui,
    patterns: impl Iterator<Item = &'a str>,
    mut removed: Option<&mut Vec<String>>,
) {
    let cols = ((ui.available_width() / (ui.text_style_height(&egui::TextStyle::Monospace) * 8.7))
        as usize)
        .clamp(1, 4);
    Grid::new("built-in ignore patterns")
        .num_columns(cols)
        .spacing([16.0, 3.0])
        .min_col_width((ui.available_width() + 16.) / cols as f32 - 16.)
        .show(ui, |ui| {
            for (i, pat) in patterns.enumerate() {
                if let Some(list) = &mut removed {
                    let mut on = !list.iter().any(|r| r == pat);
                    if tick_mark::checkbox(ui, &mut on, widgets::mono(pat)).changed() {
                        if on {
                            list.retain(|r| r != pat);
                        } else {
                            list.push(pat.to_string());
                        }
                    }
                } else {
                    ui.label(widgets::mono(pat));
                }
                if i % cols == cols - 1 {
                    ui.end_row();
                }
            }
        });
}
