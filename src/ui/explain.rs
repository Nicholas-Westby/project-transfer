//! The editor checks a draft locally, while the preview checks exactly
//! the folder pair it scanned. Only the editor samples local paths.
use super::{App, command_fields, dialogs, focus, menu, patterns, said, widgets};
use crate::core::{Action, UiState};
use crate::ignore_rules::IgnoreSpec;
use crate::ignore_rules::explain::{Answer, Query, Rules};
use crate::model::ProjectId;
use egui::{CollapsingHeader, TextEdit, Ui};

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Panel {
    folder: usize,
    suggestions: Box<super::path_suggestions::Suggestions>,
    path: String,
    asked: Option<Box<Query>>,
    result: Option<Result<Answer, String>>,
}

impl App {
    pub(super) fn explain_editor(
        &self,
        ui: &mut Ui,
        s: &UiState,
        editor: &mut patterns::Editor,
        id: Option<ProjectId>,
        global: &IgnoreSpec,
    ) {
        focus::collapsing(ui, CollapsingHeader::new("Explain a path"), |ui| {
            let choices: Vec<_> = s
                .projects
                .iter()
                .filter(|p| id.is_none_or(|id| p.id == id))
                .flat_map(|p| p.folders.iter().map(move |f| (p.id, f)))
                .collect();
            let labels: Vec<_> = choices
                .iter()
                .map(|(p, f)| match id {
                    Some(_) => f.name.clone(),
                    None => format!("{} / {}", s.project(*p).map_or("", |p| &p.name), f.name),
                })
                .collect();
            let mut list = editor.list.clone();
            if editor.ready() == Ok(true) {
                let mut draft = editor.clone();
                draft.add();
                list = draft.list;
            }
            let panel = &mut editor.explain;
            panel.choose(ui, &labels);
            let folder = choices.get(panel.folder);
            let root = folder.and_then(|(_, f)| f.local_path.clone());
            let project = match id {
                Some(_) => list.clone(),
                None => folder
                    .and_then(|(p, _)| s.me.project_ignores.get(p))
                    .cloned()
                    .unwrap_or_default(),
            };
            let mut spec = global.clone();
            if id.is_none() {
                spec.patterns.extend(list.patterns);
                spec.conditional = list.conditional;
            }
            spec.patterns.extend_from_slice(&project.patterns);
            spec.conditional.extend_from_slice(&project.conditional);
            let rules = Rules { spec, project };
            if root.is_none() && !rules.spec.conditional.is_empty() {
                widgets::small_muted(
                    ui,
                    "This folder is unavailable. Only unconditional rules can be checked here.",
                );
            } else {
                widgets::small_muted(
                    ui,
                    "Uses these edits and files on this computer. A transfer preview checks both computers.",
                );
            }
            let mut check = panel.input(ui);
            if panel
                .asked
                .as_ref()
                .is_some_and(|q| q.rules != rules || q.root != root || q.path != panel.path)
            {
                panel.asked = None;
            }
            if !check
                && panel.asked.is_none()
                && let Some(dir) = root.as_deref()
            {
                check = panel.suggestions.local(self, ui, s, dir, &mut panel.path);
            }
            if check {
                let q = Box::new(Query {
                    id: uuid::Uuid::new_v4(),
                    root,
                    path: panel.path.clone(),
                    rules,
                });
                self.act(Action::ExplainPath(q.clone()));
                panel.asked = Some(q);
            }
            if let Some(q) = &panel.asked {
                if let Some((_, answer)) = s.explanation.as_ref().filter(|(key, _)| *key == q.id) {
                    show(ui, answer);
                } else {
                    widgets::muted(ui, "Checking this path…");
                }
            }
        });
    }
}

impl Panel {
    fn choose(&mut self, ui: &mut Ui, names: &[String]) {
        if self.folder >= names.len() {
            self.folder = 0;
            self.result = None;
        }
        let Some(label) = names.get(self.folder) else {
            return;
        };
        if names.len() == 1 {
            widgets::muted(ui, format!("Inside {label}"));
            return;
        }
        let button = widgets::dropdown(ui, egui::RichText::new(format!("Inside {label}")), true);
        menu::under(&button, "Choose project folder")
            .start(self.folder)
            .show(|ui| {
                super::scroll::show(ui, egui::ScrollArea::vertical().max_height(250.), |ui| {
                    for (i, name) in names.iter().enumerate() {
                        if super::marks::choice(ui, self.folder == i, name).clicked() {
                            self.folder = i;
                            self.asked = None;
                            *self.suggestions = Default::default();
                            self.result = None;
                            ui.close();
                        }
                    }
                });
            });
    }

    fn input(&mut self, ui: &mut Ui) -> bool {
        widgets::small_muted(
            ui,
            "Start inside the selected folder, for example src/main.rs. No leading / is needed. End folders with /. Type a file name to find its path.",
        );
        let (r, pressed) = ui
            .horizontal_wrapped(|ui| {
                let width = (ui.available_width() - 115.).max(140.);
                let r = widgets::field(
                    ui,
                    TextEdit::singleline(&mut self.path)
                        .desired_width(width)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(widgets::hint("src/App/bin/tool.dll").monospace()),
                );
                command_fields::named(&r, "Relative path", &self.path);
                let pressed = ui
                    .add_enabled(
                        !self.path.trim().is_empty(),
                        egui::Button::new("Check path"),
                    )
                    .clicked();
                (r, pressed)
            })
            .inner;
        if r.changed() {
            self.result = None;
        }
        let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            // Enter takes the keyboard out of a field: back in, for the
            // next path.
            r.request_focus();
        }
        pressed || (entered && !self.path.trim().is_empty())
    }

    pub(super) fn preview(
        &mut self,
        ui: &Ui,
        s: &UiState,
        over: &super::ignore_sheet::Over,
        peer: &str,
    ) -> bool {
        let r = dialogs::sheet(ui, "explain path", 560., true, |ui| {
            dialogs::sheet_title(ui, "Explain a path");
            dialogs::sheet_body(ui, |ui| {
                let mut choices = Vec::new();
                let mut labels = Vec::new();
                for &(name, p) in over {
                    for f in &p.folders {
                        labels.push(
                            name.map_or_else(|| f.name.clone(), |n| format!("{n} / {}", f.name)),
                        );
                        choices.push((p, f));
                    }
                }
                self.choose(ui, &labels);
                let Some(&(p, f)) = choices.get(self.folder) else {
                    widgets::muted(ui, "No folders were scanned.");
                    return;
                };
                widgets::small_muted(
                    ui,
                    format!("Using this preview's scan of both copies, here and on {peer}."),
                );
                let mut check = self.input(ui);
                if !check && self.result.is_none() {
                    check = self.suggestions.preview(ui, f, &mut self.path);
                }
                if !f.ignored.dirs.is_empty() {
                    ui.add_space(8.);
                    focus::collapsing(
                        ui,
                        CollapsingHeader::new(format!(
                            "Skipped folders ({})",
                            f.ignored.dirs.len()
                        )),
                        |ui| {
                            const LIMIT: usize = 100;
                            if f.ignored.dirs.len() > LIMIT {
                                widgets::small_muted(
                                    ui,
                                    "Showing the first 100. Enter any other path above.",
                                );
                            }
                            super::scroll::show(
                                ui,
                                egui::ScrollArea::vertical().max_height(160.),
                                |ui| {
                                    for dir in f.ignored.dirs.iter().take(LIMIT) {
                                        if ui.button(widgets::mono(format!("{dir}/"))).clicked() {
                                            self.path = format!("{dir}/");
                                            check = true;
                                        }
                                    }
                                },
                            );
                        },
                    );
                }
                if check {
                    // A skipped folder is one even without its last slash,
                    // however its path is typed.
                    let typed = self.path.trim().replace('\\', "/");
                    let typed = typed.strip_prefix('/').unwrap_or(&typed);
                    let skipped = |dir: &String| dir.as_str().cmp(typed);
                    if f.ignored.dirs.binary_search_by(skipped).is_ok() {
                        self.path = format!("{typed}/");
                    }
                    let id = p.local_id();
                    let mut spec = IgnoreSpec::for_project(&s.me, id);
                    spec.send_everything = p.request.send_everything;
                    let rules = Rules {
                        spec,
                        project: s.me.project_ignores.get(&id).cloned().unwrap_or_default(),
                    };
                    self.result = Some(
                        rules
                            .preview(&self.path, &f.ignored.evidence, peer)
                            .map_err(|e| format!("{e:#}")),
                    );
                }
                if let Some(answer) = &self.result {
                    show(ui, answer);
                }
            });
            ui.add_space(12.);
            dialogs::right_row(ui, |ui| ui.button("Close").clicked()).inner
        });
        r.dismissed || r.inner
    }
}

fn show(ui: &mut Ui, answer: &Result<Answer, String>) {
    ui.add_space(6.);
    match answer {
        Ok(a) => {
            let head = if a.ignored { "Ignored" } else { "Included" };
            let r = ui.strong(format!("{head} · {}", a.reason));
            said::polite(ui, &r);
            ui.label(&a.detail);
        }
        Err(e) => {
            widgets::error_text(ui, e);
        }
    }
}
