//! The sheets of the computer that asks for remote commands: the list of
//! everything the selected computer runs for this one, by project, and
//! the sheet that asks for a command's input values before it runs.

use super::chain_view::{StepValues, steps_with_boxes};
use super::input_values::{Judge, Values};
use super::organize::Item;
use super::remote_rows::offered;
use super::run_sheet::{description, script};
use super::theme::Palette;
use super::widgets;
use super::{App, Sheet, between, dialogs, rows};
use crate::chain::Sent;
use crate::core::UiState;
use crate::model::{CommandId, CommandView, InstanceId, ProjectId};
use crate::protocol::RemoteCommand;
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use egui::Ui;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub peer: InstanceId,
    /// Of `id`, which a transfer can bring into a second project there.
    project: ProjectId,
    pub id: CommandId,
    /// What has been typed for its inputs.
    pub values: Values,
    /// The same for each step of a chain.
    steps: StepValues,
    /// The chain as the sheet last showed it. What is typed is for the
    /// steps of that one.
    stamp: Option<String>,
    /// The chain changed since something was typed for it.
    changed: bool,
    /// Opened from the list of remote commands, which comes back after.
    pub in_list: bool,
}

impl Draft {
    pub fn of(peer: InstanceId, c: &RemoteCommand, in_list: bool) -> Draft {
        Draft {
            peer,
            project: c.project,
            id: c.id,
            values: Values::default(),
            steps: StepValues::default(),
            stamp: None,
            changed: false,
            in_list,
        }
    }

    fn is_for(&self, c: &RemoteCommand) -> bool {
        (c.project, c.id) == (self.project, self.id)
    }

    /// Whether nothing is typed or chosen yet.
    fn blank(&self) -> bool {
        self.values.blank() && self.steps.blank()
    }

    /// Asks again for the values of a chain that isn't the one they were
    /// typed for: its steps have other places, or run something else.
    fn follow(&mut self, c: &RemoteCommand) {
        let stamp = c.chain.as_ref().map(|o| o.stamp.clone());
        if self.stamp == stamp {
            return;
        }
        self.stamp = stamp;
        let steps = c.chain.as_ref().map(|o| StepValues::of(&o.chain));
        let typed = std::mem::replace(&mut self.steps, steps.unwrap_or_default());
        self.changed |= !typed.blank();
    }

    /// The values and the files to run `c` with, or nothing while one of
    /// them doesn't fit.
    fn given(&mut self, c: &RemoteCommand, judge: Judge) -> Option<Sent> {
        match &c.chain {
            Some(o) => {
                let args = self.steps.args(&o.chain, judge)?;
                self.steps
                    .combined_problem()
                    .is_none()
                    .then(|| o.chain.sent(args))
            }
            None => self.values.to_run(&c.line, &c.input_types, judge),
        }
    }
}

impl App {
    pub(super) fn remote_commands_sheet(&mut self, ui: &mut Ui, s: &UiState) {
        // Nothing left to list: unpaired, another computer chosen, or the
        // last command taken back.
        let Some((peer, list)) = offered(s) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let name = &peer.peer.name;
        let r = dialogs::sheet(ui, "remote_commands", 600.0, true, |ui| {
            dialogs::sheet_title(ui, &format!("Commands on {name}"));
            dialogs::sheet_body(ui, |ui| {
                let has = |kind: &str| list.iter().any(|c| c.builtin.as_deref() == Some(kind));
                let mut built_in = String::new();
                if has(PULL_FILES) {
                    built_in = format!(
                        " Pull files copies a project's files from {name} to this computer and \
                         runs nothing there."
                    );
                }
                if has(PUSH_FILES) {
                    built_in += &format!(
                        " Push files copies a project's files from this computer to {name} and \
                         runs nothing there."
                    );
                }
                widgets::small_muted(
                    ui,
                    format!(
                        "{name} keeps these commands and runs them there. They can only be \
                         changed on {name}.{built_in}"
                    ),
                );
                ui.add_space(6.);
                let compact = s.me.command_view == CommandView::Compact;
                let mut search = |ui: &mut Ui| {
                    self.view
                        .remote_search
                        .field(ui, peer.peer.id, "Search remote commands");
                    let rows = list.iter().map(|c| Item::There(peer, c));
                    if !compact {
                        super::command_search::collapse(ui, s, rows, &mut self.view.hidden_output);
                    }
                };
                let toggle = |ui: &mut Ui| super::compact::toggle(ui, s.me.command_view);
                let view = if ui.available_width() < 470. {
                    ui.horizontal_wrapped(search);
                    toggle(ui)
                } else {
                    ui.horizontal(|ui| {
                        search(ui);
                        rows::at_end(ui, "compact view", 0.0, toggle)
                    })
                    .inner
                };
                self.set_command_view(view);
                let query = self.view.remote_search.query();
                let filtered: Vec<_> = list
                    .iter()
                    .filter(|c| {
                        let ends = between::there(peer, c).unwrap_or_default();
                        super::command_search::matches(
                            &query,
                            &[&c.label, &c.description, &c.project_name, &ends],
                        )
                    })
                    .collect();
                if !query.is_empty() {
                    super::command_search::count(ui, filtered.len(), list.len());
                }
                let found = self.view.remote_search.enter.results(ui);
                let mut project = None;
                let mut apart = false;
                for c in filtered {
                    if project != Some(c.project) {
                        project = Some(c.project);
                        widgets::next_section(ui, &c.project_name);
                    } else if apart {
                        ui.add_space(6.0);
                    }
                    let row = |app: &mut App, ui: &mut Ui| app.remote_row(ui, s, peer, c, true);
                    apart = match compact {
                        true => self.compact_row(ui, s, Item::There(peer, c), true, row),
                        false => {
                            super::focus::keep(ui, (c.project, c.id), |ui| row(self, ui));
                            true
                        }
                    };
                }
                let enter = &mut self.view.remote_search.enter;
                enter.lead(ui, found, !compact);
            });
            ui.add_space(12.0);
            dialogs::right_row(ui, |ui| ui.button("Close").clicked()).inner
        });
        // A row may have opened the sheet that asks for values.
        if (r.inner || r.dismissed) && self.view.sheet == Sheet::RemoteCommands {
            self.view.sheet = Sheet::None;
        }
    }

    pub(super) fn run_remote_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let back = match d.in_list {
            true => Sheet::RemoteCommands,
            false => Sheet::None,
        };
        // No longer offered: nothing is left to run.
        let found = s.peer(d.peer).zip(s.remote_commands.get(&d.peer));
        let Some((peer, c)) =
            found.and_then(|(p, all)| Some((p, all.iter().find(|c| d.is_for(c))?)))
        else {
            self.view.sheet = back;
            return;
        };
        let name = &peer.peer.name;
        let judge = Judge::There(c.os);
        let picker = &*self.picker;
        d.follow(c);
        let wide = match c.chain.is_some() {
            true => 600.0,
            false => 520.0,
        };
        // Typed values aren't lost to a stray click outside or Escape.
        let blank = d.blank();
        let r = dialogs::sheet(ui, "run_remote", wide, blank, |ui| {
            let title = format!("Run {} on {name}", c.label);
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                if !c.description.is_empty() {
                    description(ui, &c.description);
                }
                // Drawn from the text as it is now, which is the text that
                // runs, with the types its computer says it has now.
                match &c.chain {
                    Some(o) => {
                        if d.changed {
                            widgets::caution(
                                ui,
                                &format!(
                                    "The chain changed on {name} while this was open, so enter \
                                     its values again."
                                ),
                            );
                        }
                        steps_with_boxes(ui, &o.chain, &mut d.steps, (judge, c.os), picker);
                    }
                    None => {
                        script(ui, &c.line, Palette::of(ui.ctx()).muted());
                        d.values
                            .boxes(ui, &c.line, &c.input_types, judge, picker, &[]);
                    }
                }
                ui.add_space(6.0);
                widgets::small_muted(ui, goes(name, c, &d));
            });
            let problem = d.steps.combined_problem();
            if let Some(why) = &problem {
                widgets::error_text(ui, why);
            }
            dialogs::button_row(
                ui,
                &format!("Run {}", c.label),
                false,
                peer.online && problem.is_none(),
            )
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = back,
            (_, Some(true)) => match d.given(c, judge) {
                Some((values, files)) => {
                    self.view.sheet = back;
                    self.run_remote_now(d.peer, c, d.in_list, values, files);
                }
                // A value doesn't fit: the sheet stays open and says which.
                None => self.view.sheet = Sheet::RunRemote(d),
            },
            _ => self.view.sheet = Sheet::RunRemote(d),
        }
    }
}

/// What leaves this computer once `c` runs on the one called `name`.
fn goes(name: &str, c: &RemoteCommand, d: &Draft) -> String {
    let files = d.values.files.values().any(|f| !f.is_empty()) || d.steps.any_files();
    let what = match files {
        true => "The values and copies of the files",
        false => "The values",
    };
    let runs = match c.chain.is_some() {
        true => "chain",
        false => "command",
    };
    format!("{what} go to {name}, which runs the {runs} with them.")
}
