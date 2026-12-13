//! Review every step before starting. Values belong to a particular
//! occurrence of a step, even if a command appears more than once.
use super::input_values::{Judge, Values};
use super::theme::Palette;
use super::{App, Sheet, chain_editor, dialogs, widgets};
use crate::chain::{Args, Chain, member};
use crate::core::{Action, UiState};
use crate::model::{CommandId, Project, ProjectId};
use egui::{Label, RichText, Ui};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    hash: Result<String, String>,
    values: Vec<Values>,
}

impl Draft {
    pub fn new(p: &Project, id: CommandId, chain: &Chain) -> Self {
        let mut values = vec![Values::default(); chain.len_steps()];
        // Focus starts at the top so a prompt at the end never scrolls
        // a new script off the sheet before the user has seen it.
        for entry in &mut values {
            entry.focused = true;
        }
        Self {
            project: p.id,
            id,
            hash: chain.review(p),
            values,
        }
    }
}

impl App {
    pub(super) fn chain_review_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        let Some(p) = s.project(d.project) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let Some((c, chain)) = p
            .commands
            .iter()
            .find(|c| c.id == d.id && !c.deleted)
            .and_then(|c| Some((c, c.chain.as_ref()?)))
        else {
            self.view.sheet = Sheet::None;
            return;
        };
        let here = p
            .folders
            .iter()
            .find(|f| f.id == p.primary)
            .and_then(|f| f.local_path.as_deref());
        let judge = Judge::Here(here);
        let now = chain.review(p);
        let changed = now != d.hash;
        let blank = d.values.iter().all(Values::blank);
        let r = dialogs::sheet(ui, "review chain", 560., blank, |ui| {
            dialogs::sheet_title(ui, &format!("Run {}?", c.label));
            dialogs::sheet_body(ui, |ui| {
                if let Err(why) = &now {
                    widgets::error_text(ui, why);
                    return;
                }
                if changed {
                    widgets::caution(
                        ui,
                        "A step or its folder changed. Review the new chain and enter its inputs again.",
                    );
                    return;
                }
                if let Some(path) = here {
                    widgets::muted(ui, "Runs on this computer in");
                    ui.label(widgets::mono(widgets::display_path(path)));
                }
                widgets::small_muted(
                    ui,
                    "Check each script before running. Skipped steps leave the last result unchanged. A failure still counts against the group and chain after recovery.",
                );
                let mut inputs = d.values.iter_mut();
                for (i, g) in chain.groups.iter().enumerate() {
                    ui.add_space(8.);
                    chain_editor::frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            widgets::badge(ui, &format!("Group {}", i + 1));
                            ui.label(RichText::new(&g.name).strong());
                            if i > 0 {
                                use crate::chain::When;
                                widgets::muted(
                                    ui,
                                    match g.when {
                                        When::Always => "Always",
                                        When::Success => "If the previous group succeeds",
                                        When::Failure => "If the previous group fails",
                                        When::AllPassed => "If all earlier groups passed",
                                        When::AnyFailed => "If any earlier group failed",
                                    },
                                );
                            }
                        });
                        for (j, step) in g.steps.iter().enumerate() {
                            let cmd = member(p, step.command).expect("reviewed step");
                            let fields = inputs.next().expect("same review");
                            ui.push_id((i, j), |ui| {
                                ui.separator();
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{}.{}   {}",
                                            i + 1,
                                            j + 1,
                                            cmd.label
                                        ))
                                        .strong(),
                                    );
                                    if j > 0 {
                                        use crate::chain::When;
                                        widgets::badge(
                                            ui,
                                            match step.when {
                                                When::Always => "Always",
                                                When::Success => "If the last step passed",
                                                When::Failure => "If the last step failed",
                                                When::AllPassed => {
                                                    "If all earlier steps in this group passed"
                                                }
                                                When::AnyFailed => {
                                                    "If any earlier step in this group failed"
                                                }
                                            },
                                        );
                                    }
                                    if cmd.created_on != crate::model::Os::current() {
                                        widgets::muted(
                                            ui,
                                            format!("Made on {}", cmd.created_on.name()),
                                        );
                                    }
                                });
                                if !cmd.description.is_empty() {
                                    widgets::small_muted(ui, &cmd.description);
                                }
                                ui.add(
                                    Label::new(
                                        widgets::mono(&cmd.line).color(Palette::of(ui.ctx()).ink),
                                    )
                                    .wrap(),
                                );
                                fields.boxes(ui, &cmd.line, &cmd.input_types, judge, &*self.picker);
                            });
                        }
                    });
                }
            });
            let label = if now.is_err() {
                "Edit chain"
            } else if changed {
                "Review changes"
            } else {
                "Run chain"
            };
            dialogs::button_row(ui, label, false, true)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) if now.is_err() => {
                self.view.sheet = Sheet::EditChain(chain_editor::Draft::edit(p.id, c, chain))
            }
            (_, Some(true)) if changed => {
                self.view.sheet = Sheet::RunChain(Draft::new(p, c.id, chain))
            }
            (_, Some(true)) => {
                let steps = chain.groups.iter().flat_map(|g| &g.steps);
                let args: Option<Vec<_>> = steps
                    .zip(&mut d.values)
                    .map(|(step, fields)| {
                        let cmd = member(p, step.command)?;
                        let (values, files) = fields.to_run(&cmd.line, &cmd.input_types, judge)?;
                        Some(Args { values, files })
                    })
                    .collect();
                if let (Some(args), Ok(hash)) = (args, now) {
                    self.view.hidden_output.remove(&c.id);
                    self.act(Action::RunChain(p.id, c.id, hash, args));
                    self.view.sheet = Sheet::None;
                } else {
                    self.view.sheet = Sheet::RunChain(d);
                }
            }
            _ => self.view.sheet = Sheet::RunChain(d),
        }
    }
}
