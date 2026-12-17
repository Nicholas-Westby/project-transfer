//! A project's additions live with its folders. The global defaults stay
//! in Settings, with a read-only summary here.

use super::patterns::{self, Editor};
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, Sheet, dialogs, focus, tick_mark, widgets};
use crate::core::{Action, UiState};
use crate::ignore_rules::{CONDITIONAL_DEFAULTS, Conditional, IgnoreSpec, ProjectIgnores};
use crate::model::ProjectId;
use egui::{CollapsingHeader, Ui};

pub(super) fn defaults(ui: &mut Ui, list: &mut ProjectIgnores, removed: &[String]) {
    widgets::section(ui, "Conditional defaults");
    widgets::small_muted(
        ui,
        "Skip these folders only when the matching file is in the same directory on either computer.",
    );
    for &(pattern, name) in CONDITIONAL_DEFAULTS {
        let rule = Conditional::new(pattern, name);
        let mut on = list.conditional.contains(&rule);
        ui.horizontal_wrapped(|ui| {
            let label = format!("{pattern} alongside {name}");
            let text = format!("{pattern:<7}  alongside  {name}");
            let r = tick_mark::checkbox(ui, &mut on, widgets::mono(text));
            super::said::checkbox(&r, on, &label);
            if r.changed() {
                if on {
                    list.conditional.push(rule);
                } else {
                    list.conditional.retain(|r| r != &rule);
                }
            }
            if on && !removed.iter().any(|p| p == pattern) {
                widgets::small_muted(ui, format!("Untick {pattern} above to keep it elsewhere."));
            }
        });
    }
}

impl App {
    pub(super) fn project_ignores_button(&mut self, ui: &mut Ui, s: &UiState, id: ProjectId) {
        let list = s.me.project_ignores.get(&id);
        let label = match list.map_or(0, ProjectIgnores::len) {
            0 => "Project ignores".to_string(),
            n => format!("Project ignores ({n})"),
        };
        let color = Palette::of(ui.ctx()).route;
        let button = widgets::quiet(ui, &label, Some(color))
            .tip("Add ignore patterns for this project only. Global rules still apply.");
        let button = if let Some(p) = s
            .remote_projects
            .get(&id)
            .filter(|_| s.project(id).is_none())
        {
            super::said::named(button, &format!("{label} for {}", p.name))
        } else {
            button
        };
        if button.clicked() {
            self.view.sheet = Sheet::ProjectIgnores(
                id,
                Editor {
                    list: list.cloned().unwrap_or_default(),
                    ..Default::default()
                },
            );
        }
    }

    pub(super) fn project_ignores_sheet(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        id: ProjectId,
        mut d: Editor,
    ) {
        let (name, folders): (_, Vec<_>) = if let Some(p) = s.project(id) {
            (&p.name, p.folders.iter().map(|f| f.name.as_str()).collect())
        } else if let Some(p) = s.remote_projects.get(&id) {
            (&p.name, p.folders.iter().map(|f| f.name.as_str()).collect())
        } else {
            self.view.sheet = Sheet::None;
            return;
        };
        let saved = s.me.project_ignores.get(&id).cloned().unwrap_or_default();
        let untouched = d.list == saved && d.pattern.is_empty() && d.alongside.is_none();
        let r = dialogs::sheet(ui, "project ignores", 580.0, untouched, |ui| {
            dialogs::sheet_title(ui, "Project ignores");
            dialogs::sheet_body(ui, |ui| {
                ui.strong(name);
                widgets::small_muted(
                    ui,
                    "These rules apply to every folder in this project, alongside the global rules in Settings.",
                );
                ui.add_space(10.0);
                d.show(ui, &folders, false);
                let global = IgnoreSpec::from_settings(&s.me);
                let targets = d.list.conditional.iter().map(|r| r.pattern.as_str()).chain(
                    d.alongside
                        .as_ref()
                        .map(|_| crate::ignore_rules::trim(&d.pattern)),
                );
                for pattern in targets.collect::<std::collections::BTreeSet<_>>() {
                    if global.patterns.iter().any(|p| p == pattern) {
                        widgets::small_muted(
                            ui,
                            format!(
                                "Settings already ignores {pattern} everywhere. Remove that global rule to limit it to this condition."
                            ),
                        );
                    }
                }
                super::ignore_settings::separate(ui);
                self.explain_editor(ui, s, &mut d, Some(id), &global);
                patterns::guide(ui);
                focus::collapsing(ui, CollapsingHeader::new("Rules from Settings"), |ui| {
                    inherited(ui, &global)
                });
            });
            dialogs::button_row(ui, "Save ignores", false, d.can_save())
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => Sheet::None,
            (_, Some(true)) => {
                d.add();
                let list = d.list;
                if list != saved {
                    self.act(Action::SetProjectIgnores(id, list));
                }
                Sheet::None
            }
            _ => Sheet::ProjectIgnores(id, d),
        };
    }
}

fn inherited(ui: &mut Ui, spec: &IgnoreSpec) {
    // As Settings lists them: without the app's own temp files, which are
    // always skipped and no rule to find there.
    let listed = spec.patterns.iter().map(String::as_str);
    let listed = listed.filter(|p| !p.ends_with(".pt-tmp"));
    super::ignore_settings::defaults(ui, listed, None);
    for rule in &spec.conditional {
        ui.label(widgets::mono(format!(
            "{} alongside {}",
            rule.pattern, rule.alongside
        )));
    }
    if !spec.always_include.is_empty() {
        widgets::muted(ui, "Always include");
        ui.label(widgets::mono(spec.always_include.join("   ")));
        widgets::small_muted(
            ui,
            "Always include wins over both lists, except inside a folder that is left out.",
        );
    }
}
