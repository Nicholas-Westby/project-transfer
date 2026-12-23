//! A project's commands: run, stop, read the output, add, edit, unlink,
//! delete. Under them come the ones the selected computer runs for this
//! one (`remote_rows`). The compact view shows their names alone
//! (`compact`).

use super::command_output::output_panel;
use super::input_values::Chosen;
use super::output_reveal::Panel;
use super::said;
use super::theme::Palette;
use super::widgets::{self, mono};
use super::{
    App, Confirm, Sheet, add_command, command_editor, compact, links, organize, remote_box, rows,
    run_sheet,
};
use crate::core::{Action, RunStatus, UiState};
use crate::model::{Command, CommandId, CommandView, Os, Project, ProjectId};
use egui::{Label, RichText, Ui};

impl App {
    pub(super) fn commands_section(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let mut list = organize::List::new(s, p);
        let order = list.order(s, p);
        let has_rows = list.keys().next().is_some();
        let wide = ui.available_width() >= 760.;
        let compact = s.me.command_view == CommandView::Compact;
        let buttons = |ui: &mut Ui| {
            let view = has_rows.then(|| {
                let view = compact::toggle(ui, s.me.command_view);
                links::room(ui);
                view
            });
            let organize = widgets::quiet(ui, "Organize", None).clicked();
            ui.add_space(6.);
            (view.flatten(), organize, ui.button("Add command").clicked())
        };
        let mut search = |ui: &mut Ui| {
            self.view.command_search.field(ui, p.id, "Search commands");
            // A folded command shows no output to hide.
            if !compact {
                super::command_search::collapse(ui, s, list.keys(), &mut self.view.hidden_output);
            }
        };
        let (view, organize, add) = if ui.available_width() < 400.0 {
            widgets::section(ui, "Commands");
            if ui.available_width() < 212. {
                buttons(ui)
            } else {
                ui.horizontal_wrapped(buttons).inner
            }
        } else {
            ui.horizontal(|ui| {
                widgets::section(ui, "Commands");
                if wide && has_rows {
                    ui.add_space(6.);
                    search(ui);
                }
                rows::at_end(ui, "add command", 0.0, buttons)
            })
            .inner
        };
        if organize {
            self.view.sheet = Sheet::Organize(organize::Draft {
                project: p.id,
                order: order.clone(),
                new_name: String::new(),
            });
        }
        if add {
            self.view.sheet = Sheet::AddCommand(add_command::Draft::new(p.id));
        }
        if !has_rows {
            widgets::muted(
                ui,
                "Save a command you run often, such as installing packages. It runs in the primary folder.",
            );
            return;
        }
        if !wide {
            ui.horizontal_wrapped(search);
        }
        self.set_command_view(view);
        list.filter(ui, &order, &self.view.command_search.query());
        ui.add_space(4.0);
        let mut draw = |ui: &mut Ui, items: Vec<organize::Item<'_>>| {
            for item in items {
                let row = |app: &mut App, ui: &mut Ui| match item {
                    organize::Item::Here(c) => app.command_row(ui, s, p, c),
                    organize::Item::There(peer, c) => app.remote_row(ui, s, peer, c, false),
                };
                if compact {
                    self.compact_row(ui, s, item, false, row);
                    continue;
                }
                row(self, ui);
                ui.add_space(6.0);
            }
        };
        for (n, g) in order.groups.iter().enumerate() {
            let items = list.visible(&g.rows, order.alphabetical);
            if !items.is_empty() {
                organize::card(ui, g.color, |ui| {
                    widgets::section(ui, &format!("{} · {}", n + 1, g.name));
                    draw(ui, items);
                });
            }
        }
        let items = list.visible(&order.loose, order.alphabetical);
        if !items.is_empty() && !order.groups.is_empty() {
            widgets::section(ui, "Ungrouped");
        }
        draw(ui, items);
    }

    fn command_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project, c: &Command) {
        if let Some(op) = crate::backup::Operation::of(c) {
            return self.configuration_row(s, ui, p, c, op);
        }
        if crate::remote_commands::builtin(c).is_some() {
            return self.builtin_row(ui, s, p, c);
        }
        let pal = Palette::of(ui.ctx());
        let run = s.command_runs.get(&c.id);
        let running = run.is_some_and(|r| r.status == RunStatus::Running);
        let linked = c.linked_to.is_some();
        // The command line gives way to the buttons on the right.
        let (start, (stop, unlink, edit, delete)) = rows::Ends::new(ui, ("command", c.id))
            .truncate()
            .spacing(links::gap(ui))
            .command(
                ui,
                |ui| {
                    let button = egui::Button::new(format!("▶ {}", c.label));
                    let r = super::held::button(ui, !running, button);
                    let r = said::named(r, &format!("Run {}", c.label));
                    if linked {
                        super::tips::row_badge(
                            ui,
                            "Shared",
                            &c.label,
                            "Linked to a shared command: editing it changes every project that \
                             uses it.",
                        );
                    }
                    if c.chain.is_some() {
                        super::tips::row_badge(
                            ui,
                            "Chain",
                            &c.label,
                            "Runs commands of this project, one after another.",
                        );
                    }
                    remote_box::kept_badge(ui, s, p, c);
                    let note = (c.created_on != Os::current()).then(|| {
                        let text = format!("Made on {}", os_name(c.created_on));
                        RichText::new(text).small().color(pal.muted())
                    });
                    let room = note.as_ref().map_or(0.0, |n| {
                        widgets::text_width(ui, n.clone()) + ui.spacing().item_spacing.x
                    });
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - room).max(0.0));
                        if let Some(chain) = &c.chain {
                            let summary = super::chain_editor::summary(chain);
                            ui.label(RichText::new(summary).color(pal.muted()));
                        } else {
                            ui.label(mono(&c.line).color(pal.muted()));
                        }
                    });
                    if let Some(n) = note {
                        ui.label(n);
                    }
                    r.clicked()
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    let of = |verb: &str| format!("{verb} {}", c.label);
                    let stop = running
                        && said::named(widgets::quiet(ui, "Stop", Some(pal.removed)), &of("Stop"))
                            .clicked();
                    self.history_button(
                        ui,
                        s,
                        p.id,
                        crate::model::groups::Row::Here(c.id),
                        &c.label,
                        false,
                    );
                    let unlink = linked
                        && said::named(widgets::quiet(ui, "Unlink", None), &of("Unlink")).clicked();
                    let edit = said::named(widgets::quiet(ui, "Edit", None), &of("Edit")).clicked();
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                    let delete = said::named(delete, &of("Delete")).clicked();
                    (stop, unlink, edit, delete)
                },
            );
        if !c.description.is_empty() {
            let text = RichText::new(&c.description).small().color(pal.muted());
            ui.add(Label::new(text).wrap());
        }
        if start {
            if let Some(chain) = &c.chain {
                self.view.sheet = Sheet::RunChain(super::chain_review::Draft::new(p, c.id, chain));
            } else {
                self.request_run(p.id, c);
            }
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = if let Some(chain) = &c.chain {
                Sheet::EditChain(super::chain_editor::Draft::edit(p, c, chain))
            } else {
                Sheet::EditCommand(command_editor::Draft::of(p.id, c))
            };
        }
        if unlink {
            self.act(Action::UnlinkCommand(p.id, c.id));
        }
        if stop {
            self.act(Action::StopCommand(c.id));
        }
        if let Some(run) = run {
            output_panel(ui, &mut self.view, Panel::Here(c.id), &c.label, run, None);
        }
    }

    /// Runs at once, or opens the run sheet when the command is new here or
    /// changed, or asks for values.
    fn request_run(&mut self, project: ProjectId, c: &Command) {
        if run_sheet::needed(c) {
            self.view.sheet = Sheet::RunCommand(run_sheet::Draft::of(project, c));
        } else {
            self.run_now(project, c.id, None, Vec::new(), Vec::new());
        }
    }

    /// `shown` is the hash of the text the run sheet showed, if it opened;
    /// `values` what was typed for each input, by variable, and `files`
    /// the files chosen for each input that takes them.
    pub(super) fn run_now(
        &mut self,
        project: ProjectId,
        id: CommandId,
        shown: Option<String>,
        values: Vec<(String, String)>,
        files: Chosen,
    ) {
        self.view.show_output(Panel::Here(id));
        self.act(Action::RunCommand(project, id, shown, values, files));
    }
}

pub fn os_name(os: Os) -> &'static str {
    os.name()
}
