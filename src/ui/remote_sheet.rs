//! The sheets of the computer that asks for remote commands: the list of
//! everything the selected computer runs for this one, by project, and
//! the sheet that asks for a command's input values before it runs.

use super::input_values::{Judge, Values};
use super::remote_rows::offered;
use super::run_sheet::{description, script};
use super::theme::Palette;
use super::widgets;
use super::{App, Sheet, dialogs, pull_offer};
use crate::core::UiState;
use crate::model::{CommandId, InstanceId};
use crate::protocol::RemoteCommand;
use egui::Ui;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub peer: InstanceId,
    pub id: CommandId,
    /// What has been typed for its inputs.
    pub values: Values,
    /// Opened from the list of remote commands, which comes back after.
    pub in_list: bool,
}

impl Draft {
    pub fn of(peer: InstanceId, c: &RemoteCommand, in_list: bool) -> Draft {
        Draft {
            peer,
            id: c.id,
            values: Values::default(),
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
                let pushes = if list
                    .iter()
                    .any(|c| c.builtin.as_deref() == Some(crate::remote_commands::PUSH_FILES))
                {
                    " Push files previews a transfer from here to that computer and runs nothing there."
                } else {
                    ""
                };
                let built_in = match pull_offer::among(list) {
                    true => {
                        " Pull files is built in: it copies a project's files to this \
                             computer and runs nothing there."
                    }
                    false => "",
                };
                widgets::small_muted(
                    ui,
                    format!(
                        "{name} keeps these commands and runs them there when you choose one. \
                         They can only be changed on {name}.{built_in}{pushes}"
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
        let judge = Judge::There(c.os);
        let picker = &*self.picker;
        // Typed values aren't lost to a stray click outside or Escape.
        let blank = d.values.blank();
        let r = dialogs::sheet(ui, "run_remote", 520.0, blank, |ui| {
            let title = format!("Run {} on {name}", c.label);
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                if !c.description.is_empty() {
                    description(ui, &c.description);
                }
                script(ui, &c.line, Palette::of(ui.ctx()).muted());
                // Drawn from the text as it is now, which is the text that
                // runs, with the types its computer says it has now.
                d.values.boxes(ui, &c.line, &c.input_types, judge, picker);
                ui.add_space(6.0);
                let sent = match d.values.files.values().any(|f| !f.is_empty()) {
                    true => format!(
                        "The values and copies of the files go to {name}, which runs the \
                         command with them."
                    ),
                    false => format!("The values go to {name}, which runs the command with them."),
                };
                widgets::small_muted(ui, sent);
            });
            dialogs::button_row(ui, &format!("Run {}", c.label), false, peer.online)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = back,
            (_, Some(true)) => match d.values.to_run(&c.line, &c.input_types, judge) {
                Some((values, files)) => {
                    self.view.sheet = back;
                    self.run_remote_now(d.peer, c, values, files);
                }
                // A value doesn't fit: the sheet stays open and says which.
                None => self.view.sheet = Sheet::RunRemote(d),
            },
            _ => self.view.sheet = Sheet::RunRemote(d),
        }
    }
}
