//! The sheet a chain opens before it runs here. It shows every step with
//! the text it has now and asks for the values of its inputs. The run
//! carries a hash of what it showed, so a step that changes after the
//! click is refused rather than run unseen.

use super::chain_editor::{self, live};
use super::chain_view::{StepValues, steps_with_boxes};
use super::input_files::Chooser;
use super::input_values::Judge;
use super::run_sheet::description;
use super::{App, Sheet, dialogs, widgets};
use crate::chain::{Chain, runs_in};
use crate::core::{Action, UiState};
use crate::model::{CommandId, Os, Project, ProjectId};
use egui::Ui;

const HOW_IT_RUNS: &str = "Check each command before you run the chain. Steps run from top to \
    bottom, one at a time. One that is skipped counts neither as passed nor as failed. If a step \
    fails, so does the chain, even when a later one puts it right.";

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    /// `Chain::review` of what the sheet first showed.
    hash: Result<String, String>,
    values: StepValues,
}

impl Draft {
    /// For the chain `id` of `p`, one of the projects `all`.
    pub fn new(all: &[Project], p: &Project, id: CommandId, chain: &Chain) -> Self {
        Self {
            project: p.id,
            id,
            hash: chain.review(all, p),
            values: StepValues::of(chain),
        }
    }
}

impl App {
    pub(super) fn chain_review_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        let found = s.project(d.project);
        // Deleted meanwhile: nothing is left to run.
        let Some((p, (c, chain))) = found.and_then(|p| Some((p, live(p, d.id)?))) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let all = &s.projects;
        let here = runs_in(p);
        let judge = Judge::Here(here);
        let shown = chain.outline(all, p).map(|o| o.chain);
        // Its own project's folder, or that of a step's.
        let mut used = chain.projects(all, p).into_iter();
        let unplaced = used.find(|p| shown.is_ok() && runs_in(p).is_none());
        let needs_folder = unplaced.and_then(|p| {
            let primary = p.folders.iter().find(|f| f.id == p.primary)?;
            Some((p, primary))
        });
        let now = chain.review(all, p);
        // There was no review or input to discard while the folder was missing.
        if d.hash.is_err() && now.is_ok() {
            d = Draft::new(all, p, c.id, chain);
        }
        let changed = now != d.hash;
        let blank = d.values.blank();
        let chooser = Chooser {
            picker: &*self.picker,
            previews: &s.previews,
        };
        let r = dialogs::sheet(ui, "review chain", 600.0, blank, |ui| {
            dialogs::sheet_title(ui, &format!("Run {}?", c.label));
            dialogs::sheet_body(ui, |ui| {
                if !c.description.is_empty() {
                    description(ui, &c.description);
                }
                let shown = match (&now, &shown) {
                    (Err(why), _) | (_, Err(why)) => {
                        widgets::error_text(ui, why);
                        return;
                    }
                    (Ok(_), Ok(shown)) => shown,
                };
                if changed {
                    widgets::caution(
                        ui,
                        "A step, its command or the folder changed while this was open. Review \
                         the chain again, and enter its values again.",
                    );
                    return;
                }
                if let Some(path) = here {
                    widgets::muted(ui, "Runs on this computer in");
                    ui.label(widgets::mono(widgets::display_path(path)));
                }
                widgets::small_muted(ui, HOW_IT_RUNS);
                ui.add_space(8.0);
                let on = (judge, Os::current());
                steps_with_boxes(ui, shown, &mut d.values, on, chooser);
            });
            let label = match (&now, changed) {
                (Err(_), _) if needs_folder.is_some() => "Choose primary folder…",
                (Err(_), _) => "Edit chain",
                (Ok(_), true) => "Review changes",
                (Ok(_), false) => "Run chain",
            };
            dialogs::button_row(ui, label, false, true)
        });
        self.view.sheet = match (r.dismissed, r.inner, now) {
            (true, ..) | (_, Some(false), _) => Sheet::None,
            (_, Some(true), Err(_)) => match needs_folder {
                Some((whose, folder)) => {
                    self.pick_path(whose, folder);
                    Sheet::RunChain(d)
                }
                None => Sheet::EditChain(chain_editor::Draft::edit(all, p, c, chain)),
            },
            (_, Some(true), _) if changed => Sheet::RunChain(Draft::new(all, p, c.id, chain)),
            (_, Some(true), Ok(hash)) => {
                let args = shown.ok().and_then(|s| d.values.args(&s, judge));
                match args {
                    Some(args) => {
                        self.view
                            .show_output(super::output_reveal::Panel::Here(c.id));
                        self.act(Action::RunChain(p.id, c.id, hash, args));
                        Sheet::None
                    }
                    // A value doesn't fit: the sheet stays open and says which.
                    None => Sheet::RunChain(d),
                }
            }
            _ => Sheet::RunChain(d),
        }
    }
}
