//! The sheets of the computer that asks for remote commands: the list of
//! everything the selected computer runs for this one, by project, and
//! the sheet that asks for a command's input values before it runs.

use super::remote_rows::offered;
use super::run_sheet::{description, script, value_box};
use super::theme::Palette;
use super::widgets;
use super::{App, Sheet, dialogs};
use crate::command_inputs;
use crate::core::UiState;
use crate::model::{CommandId, InstanceId};
use crate::protocol::RemoteCommand;
use egui::Ui;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub peer: InstanceId,
    pub id: CommandId,
    /// What has been typed, by variable.
    pub values: BTreeMap<String, String>,
    /// The first box has had the keyboard once, so typing can start at once.
    pub focused: bool,
    /// Opened from the list of remote commands, which comes back after.
    pub in_list: bool,
}

impl Draft {
    pub fn of(peer: InstanceId, c: &RemoteCommand, in_list: bool) -> Draft {
        Draft {
            peer,
            id: c.id,
            values: BTreeMap::new(),
            focused: false,
            in_list,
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
                widgets::small_muted(
                    ui,
                    format!(
                        "{name} keeps these commands and runs them there when you click one. \
                         They can only be changed on {name}."
                    ),
                );
                let mut project = None;
                for c in list {
                    if project != Some(c.project) {
                        project = Some(c.project);
                        ui.add_space(10.0);
                        widgets::section(ui, &c.project_name);
                        ui.add_space(2.0);
                    }
                    self.remote_row(ui, s, peer, c, true);
                    ui.add_space(6.0);
                }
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
            found.and_then(|(p, all)| Some((p, all.iter().find(|c| c.id == d.id)?)))
        else {
            self.view.sheet = back;
            return;
        };
        let name = &peer.peer.name;
        // Drawn from the text as it is now, which is the text that runs.
        let asked = command_inputs::inputs(&c.line);
        // Typed values aren't lost to a stray click outside or Escape.
        let blank = d.values.values().all(|v| v.trim().is_empty());
        let r = dialogs::sheet(ui, "run_remote", 520.0, blank, |ui| {
            let title = format!("Run {} on {name}", c.label);
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                if !c.description.is_empty() {
                    description(ui, &c.description);
                }
                script(ui, &c.line, Palette::of(ui.ctx()).muted());
                for (n, input) in asked.iter().enumerate() {
                    let value = d.values.entry(input.var.clone()).or_default();
                    value_box(ui, input, value, n == 0 && !d.focused);
                }
                ui.add_space(6.0);
                widgets::small_muted(
                    ui,
                    format!("The values go to {name}, which runs the command with them."),
                );
            });
            d.focused = true;
            dialogs::button_row(ui, &format!("Run {}", c.label), false, peer.online)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = back,
            (_, Some(true)) => {
                let values = asked
                    .iter()
                    .map(|i| {
                        let v = d.values.get(&i.var).map_or("", |v| v.trim_end());
                        (i.var.clone(), v.to_string())
                    })
                    .collect();
                self.view.sheet = back;
                self.run_remote_now(d.peer, c, values);
            }
            _ => self.view.sheet = Sheet::RunRemote(d),
        }
    }
}
