//! A project's commands: run, stop, read the output, add, edit, unlink,
//! delete. Under them come the ones the selected computer runs for this
//! one (`remote_rows`).

use super::command_output::output_panel;
use super::theme::Palette;
use super::widgets::{self, mono};
use super::{
    App, Confirm, Sheet, add_command, command_editor, links, remote_box, remote_rows, run_sheet,
};
use crate::core::{Action, RunStatus, UiState};
use crate::model::{Command, CommandId, Os, Project, ProjectId};
use egui::{Align, Label, Layout, RichText, Sides, Ui};

impl App {
    pub(super) fn commands_section(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        ui.horizontal(|ui| {
            widgets::section(ui, "Commands");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Add command").clicked() {
                    self.view.sheet = Sheet::AddCommand(add_command::Draft::new(p.id));
                }
            });
        });
        let live: Vec<&Command> = p.commands.iter().filter(|c| !c.deleted).collect();
        let remote = remote_rows::for_project(s, p.id);
        if live.is_empty() && remote.is_none() {
            widgets::muted(
                ui,
                "Save a command you run often, such as installing packages. It runs in the \
                 primary folder.",
            );
            return;
        }
        ui.add_space(4.0);
        for c in live {
            self.command_row(ui, s, p, c);
            ui.add_space(6.0);
        }
        if let Some((peer, list)) = remote {
            for c in list {
                self.remote_row(ui, s, peer, c, false);
                ui.add_space(6.0);
            }
        }
    }

    fn command_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project, c: &Command) {
        if crate::remote_commands::builtin(c).is_some() {
            return self.builtin_row(ui, s, p, c);
        }
        let pal = Palette::of(ui.ctx());
        let run = s.command_runs.get(&c.id);
        let running = run.is_some_and(|r| r.status == RunStatus::Running);
        let linked = c.linked_to.is_some();
        // The buttons on the right go first; the command line gives way.
        let (start, (delete, edit, unlink, stop)) = Sides::new()
            .shrink_left()
            .truncate()
            .spacing(links::gap(ui))
            .show(
                ui,
                |ui| {
                    let r = ui.add_enabled(!running, egui::Button::new(format!("▶ {}", c.label)));
                    if linked {
                        widgets::badge(ui, "Shared").on_hover_text(
                        "Linked to a shared command: editing it changes every project that uses \
                         it.",
                    );
                    }
                    remote_box::kept_badge(ui, s, c);
                    let note = (c.created_on != Os::current()).then(|| {
                        let text = format!("Made on {}", os_name(c.created_on));
                        RichText::new(text).small().color(pal.muted())
                    });
                    let room = note.as_ref().map_or(0.0, |n| {
                        widgets::text_width(ui, n.clone()) + ui.spacing().item_spacing.x
                    });
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - room).max(0.0));
                        ui.label(mono(&c.line).color(pal.muted()));
                    });
                    if let Some(n) = note {
                        ui.label(n);
                    }
                    r.clicked()
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed)).clicked();
                    let edit = widgets::quiet(ui, "Edit", None).clicked();
                    let unlink = linked && widgets::quiet(ui, "Unlink", None).clicked();
                    let stop = running && widgets::quiet(ui, "Stop", Some(pal.removed)).clicked();
                    (delete, edit, unlink, stop)
                },
            );
        if !c.description.is_empty() {
            let text = RichText::new(&c.description).small().color(pal.muted());
            ui.add(Label::new(text).wrap());
        }
        if start {
            self.request_run(p.id, c);
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = Sheet::EditCommand(command_editor::Draft::of(p.id, c));
        }
        if unlink {
            self.act(Action::UnlinkCommand(p.id, c.id));
        }
        if stop {
            self.act(Action::StopCommand(c.id));
        }
        if let Some(run) = run
            && !self.view.hidden_output.contains(&c.id)
            && output_panel(ui, c.id, run, None)
        {
            self.view.hidden_output.insert(c.id);
        }
    }

    /// Runs at once, or opens the run sheet when the command is new here or
    /// changed, or asks for values.
    fn request_run(&mut self, project: ProjectId, c: &Command) {
        if run_sheet::needed(c) {
            self.view.sheet = Sheet::RunCommand(run_sheet::Draft::of(project, c));
        } else {
            self.run_now(project, c.id, None, Vec::new());
        }
    }

    /// `shown` is the hash of the text the run sheet showed, if it opened;
    /// `values` what was typed for each input, by variable.
    pub(super) fn run_now(
        &mut self,
        project: ProjectId,
        id: CommandId,
        shown: Option<String>,
        values: Vec<(String, String)>,
    ) {
        self.view.hidden_output.remove(&id);
        self.act(Action::RunCommand(project, id, shown, values));
    }
}

pub fn os_name(os: Os) -> &'static str {
    os.name()
}
