//! The sheet that makes or changes a chain: its name, its steps
//! (`chain_outline`) and who may run it here (`chain_remote`). A new step
//! runs only when all before it passed, so a failed build doesn't lead to
//! a deployment.

use super::chain_outline::outline;
use super::chain_remote::{chain_box, newly_run, paused_note};
use super::command_editor::linked_note;
use super::command_fields::{description_box, name_box};
use super::remote_box::same;
use super::theme::Palette;
use super::tick_mark::{self, choice_note, grouped};
use super::tips::Tips as _;
use super::{App, Sheet, dialogs, widgets};
use crate::chain::{AllowedText, Chain, eligible};
use crate::command_text::name_problem;
use crate::core::{Action, ChainEdit, UiState};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
use egui::{RichText, Ui};

/// Where a step stands: its place in the chain, then in each group down to
/// it, from 0.
pub(super) type Path = Vec<usize>;

/// Repeat fields keep exactly what was typed, even when a number is
/// incomplete and even when the step moves in or out of a group.
pub(super) type Limits = std::collections::HashMap<Path, [String; 2]>;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    /// None for a new chain.
    pub id: Option<CommandId>,
    pub name: String,
    pub description: String,
    pub steps: Chain,
    limits: Limits,
    /// The paired computers ticked to run it here.
    pub remote: Vec<InstanceId>,
    pub gated: bool,
    pub minimum_s: Option<std::num::NonZeroU32>,
    pub share: bool,
    /// The text each of its commands had when this sheet first showed it.
    /// Saving lets the ticked computers run these and no newer ones, which
    /// may have come in without anyone reading them.
    pub seen: Vec<AllowedText>,
}

impl Draft {
    pub fn new(project: ProjectId) -> Self {
        Self {
            project,
            id: None,
            name: String::new(),
            description: String::new(),
            steps: Chain::default(),
            limits: Limits::new(),
            remote: Vec::new(),
            gated: false,
            minimum_s: None,
            share: false,
            seen: Vec::new(),
        }
    }

    /// For the chain `c` of `p`, one of the projects `all`.
    pub fn edit(all: &[Project], p: &Project, c: &Command, chain: &Chain) -> Self {
        Self {
            project: p.id,
            id: Some(c.id),
            name: c.label.clone(),
            description: c.description.clone(),
            steps: chain.clone(),
            limits: Limits::new(),
            remote: computers(c).to_vec(),
            gated: crate::remote_commands::gated(c),
            minimum_s: c.minimum_s,
            share: c.linked_to.is_some(),
            seen: chain.texts(all, p),
        }
    }

    /// Whether the chain `c` is what the sheet holds.
    fn is(&self, c: &Command) -> bool {
        c.label == self.name
            && c.description == self.description
            && c.chain.as_ref() == Some(&self.steps)
            && same(computers(c), &self.remote)
            && self.share == c.linked_to.is_some()
            && self.gated == crate::remote_commands::gated(c)
            && self.minimum_s == c.minimum_s
    }

    /// Keeps the text of every command that has just been chosen.
    fn note_shown(&mut self, all: &[Project], p: &Project) {
        for text in self.steps.texts(all, p) {
            if !self.seen.iter().any(|t| t.command == text.command) {
                self.seen.push(text);
            }
        }
    }

    pub(super) fn save(&self) -> Action {
        Action::SaveChain(Box::new(ChainEdit {
            project: self.project,
            id: self.id,
            name: self.name.clone(),
            description: self.description.clone(),
            steps: self.steps.clone(),
            computers: self.remote.clone(),
            gated: self.gated,
            minimum_s: self.minimum_s,
            share: self.share,
            seen: self.seen.clone(),
        }))
    }
}

/// The computers that may run `c` as it is saved.
fn computers(c: &Command) -> &[InstanceId] {
    c.remote.as_ref().map_or(&[], |r| &r.computers)
}

/// The chain `id` of `p`, unless it is gone or no longer one.
pub(super) fn live(p: &Project, id: CommandId) -> Option<(&Command, &Chain)> {
    let c = p.commands.iter().find(|c| c.id == id && !c.deleted)?;
    Some((c, c.chain.as_ref()?))
}

impl App {
    pub(super) fn edit_chain_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        let found = s.project(d.project).zip(d.id);
        // Deleted meanwhile: nothing is left to edit.
        let Some((p, (c, _))) = found.and_then(|(p, id)| Some((p, live(p, id)?))) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let r = dialogs::sheet(ui, "edit chain", 600.0, d.is(c), |ui| {
            dialogs::sheet_title(ui, "Edit chain");
            body(ui, s, p, &mut d, "Save chain")
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (false, Some(true)) => {
                self.act(d.save());
                Sheet::None
            }
            (false, None) => Sheet::EditChain(d),
            _ => Sheet::None,
        };
    }
}

/// "5 steps · 2 groups"
pub(super) fn summary<C>(chain: &Chain<C>) -> String {
    let steps = widgets::plural(chain.len_steps() as u64, "step", "steps");
    match chain.group_names().len() as u64 {
        0 => steps,
        n => format!("{steps}  ·  {}", widgets::plural(n, "group", "groups")),
    }
}

/// Everything in the sheet under its title. True when `save`, the words of
/// its main button, was clicked.
pub(super) fn body(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    d: &mut Draft,
    save: &str,
) -> Option<bool> {
    let saved = d.id.and_then(|id| live(p, id));
    let was = saved.map(|(c, _)| c.label.as_str());
    let all = &s.projects;
    // One without commands of its own can run other projects'.
    let has_commands = all.iter().flat_map(|p| &p.commands).any(eligible);
    dialogs::sheet_body(ui, |ui| {
        if let Some((c, _)) = saved
            && !d.remote.is_empty()
        {
            paused_note(ui, all, p, c);
        }
        name_box(ui, ("Chain name", "Build and publish"), &mut d.name, was);
        description_box(ui, &mut d.description, "Builds the app, then publishes it");
        widgets::next_label(ui, "Steps");
        if !has_commands {
            widgets::small_muted(
                ui,
                "A chain runs commands, and no project has one yet. Add one first.",
            );
            return;
        }
        widgets::small_muted(
            ui,
            "Steps run in order. The menu above a step sets when it runs. The arrows move steps \
             into or out of groups. A group fails if any step in it fails.",
        );
        ui.add_space(4.0);
        // Only what the chain lets a computer run that it didn't before.
        let (already, ticked) = (saved.map(|(_, chain)| chain.commands()), d.remote.clone());
        outline(
            ui,
            (all, p),
            &mut d.steps,
            &mut d.limits,
            &|which, found| {
                let new = already.as_ref().is_none_or(|all| !all.contains(&which));
                new.then(|| newly_run(s, found, &ticked)).flatten()
            },
        );
        d.note_shown(all, p);
        if let Some(key) = saved.and_then(|(c, _)| c.linked_to) {
            linked_note(ui, s, key);
        } else {
            ui.add_space(8.0);
            grouped(ui, |ui| {
                tick_mark::checkbox(ui, &mut d.share, "Share with other projects");
                if d.share {
                    let elsewhere = d.steps.commands().iter().any(|c| c.project.is_some());
                    let stay = match elsewhere {
                        true => " Steps from other projects still run in those projects.",
                        false => "",
                    };
                    choice_note(
                        ui,
                        format!(
                            "Sharing links the steps in this computer's library. Other projects can add the chain and its scripts together. Newly shared steps stay here. Each project keeps its own permissions and saved values.{stay}"
                        ),
                    );
                }
            });
        }
        ui.add_space(8.0);
        super::command_fields::rate_limit(ui, &mut d.minimum_s, super::command_fields::CHAIN_RATE);
        chain_box(ui, s, p, &d.steps, &mut d.remote, &mut d.gated);
    });
    let problem = if !has_commands {
        Some("Add a command first.".into())
    } else if let Err(why) = d.steps.check(all, p) {
        Some(why)
    } else if d.name.trim().is_empty() {
        Some("Give the chain a name.".into())
    } else {
        name_problem(&d.name, was)
    };
    dialogs::save_row(ui, save, problem.is_none(), |ui| {
        let pal = Palette::of(ui.ctx());
        let r = match problem {
            Some(why) => {
                let color = if d.steps.steps.is_empty() {
                    pal.muted()
                } else {
                    pal.changed
                };
                // On one line. What to do about a step is said under it too.
                let first = why.split_inclusive(". ").next().unwrap_or_default();
                let shown = match widgets::text_width(ui, &why) > ui.available_width() {
                    true => first.trim_end(),
                    false => &why,
                };
                ui.label(RichText::new(shown).small().color(color)).tip(why)
            }
            None => widgets::small_muted(ui, summary(&d.steps)),
        };
        super::said::polite(ui, &r);
    })
}
