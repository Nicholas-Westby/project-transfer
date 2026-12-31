//! A project's commands: run, stop, read the output, add, edit, unlink,
//! delete. Under them come the ones the selected computer runs for this
//! one (`remote_rows`). The compact view shows their names alone
//! (`compact`).

use super::command_groups::Shown;
use super::command_output::output_panel;
use super::input_values::Chosen;
use super::output_reveal::Panel;
use super::run_slot::{self, Last};
use super::said;
use super::theme::Palette;
use super::tour::{self, Target};
use super::widgets::{self, mono};
use super::{
    App, Confirm, Sheet, add_command, collapse, command_editor, compact, focus, links, organize,
    remote_box, rows, run_sheet,
};
use crate::core::{Action, UiState};
use crate::model::groups::Fold;
use crate::model::{Command, CommandId, CommandView, Os, Project, ProjectId};
use crate::remote_commands;
use egui::{Label, RichText, Ui};

impl App {
    pub(super) fn commands_section(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let mut list = organize::List::new(s, p);
        let mut order = list.order(s, p);
        let has_rows = list.keys().next().is_some();
        let compact = s.me.command_view == CommandView::Compact;
        let buttons = |ui: &mut Ui| {
            let organize = widgets::quiet(ui, "Organize", None);
            tour::mark(ui, Target::Organize, &organize);
            links::room(ui);
            let add = ui.button("Add command");
            tour::mark(ui, Target::Add, &add);
            (organize.clicked(), add.clicked())
        };
        // One part, on one line or on two, and the buttons one in it: what
        // has the keyboard there or after it keeps that in a window that
        // gets wider or narrower.
        let (organize, add) = focus::keep(ui, "heading", |ui| {
            let own = ui.scope_id().with("buttons");
            // What the heading and its buttons need, with a Tour button or not.
            let on_one = if s.me.hide_tours { 320.0 } else { 400.0 };
            if ui.available_width() < on_one {
                tour::heading(ui, "Commands", tour::Topic::Commands);
                return focus::keep_as(ui, own, |ui| ui.horizontal_wrapped(buttons).inner);
            }
            let line = |ui: &mut Ui| {
                tour::heading_in_row(ui, "Commands", tour::Topic::Commands);
                let end = |ui: &mut Ui| rows::at_end(ui, "add command", 0.0, buttons);
                focus::keep_as(ui, own, end)
            };
            ui.horizontal(line).inner
        });
        if organize {
            let rows: Vec<_> = list.keys().collect();
            let saved = s.me.command_order.get(&p.id);
            self.view.sheet = Sheet::Organize(organize::Draft::new(p.id, saved, &rows));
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
        let mut folds = None;
        let search = |ui: &mut Ui| {
            self.view.command_search.field(ui, p.id, "Search commands");
            let searched = !self.view.command_search.query().is_empty();
            let groups = (!searched).then_some(&order);
            let rows = collapse::Rows::new(s, list.all(), false, groups);
            folds = rows.draw(ui, &mut self.view, compact);
        };
        let view = compact::over_list(ui, s.me.command_view, search);
        self.set_command_view(view);
        if let Some(folded) = folds {
            self.act(Action::FoldCommands(p.id, Fold::All, folded));
        }
        let query = self.view.command_search.query();
        list.filter(ui, &order, &query);
        if !query.is_empty() {
            order.fold(&Fold::All, false);
        }
        ui.add_space(4.0);
        let found = self.view.command_search.enter.results(ui);
        let next = self.after_deleted(ui, &list, &order);
        let mut across = ui.available_rect_before_wrap().x_range();
        if !order.groups.is_empty() {
            across.max -= super::organize::EDGE;
        }
        self.command_groups(
            ui,
            &Shown {
                s,
                p,
                list: &list,
                order: &order,
                searched: !query.is_empty(),
                compact,
                across,
                next,
            },
        );
        let enter = &mut self.view.command_search.enter;
        enter.lead(ui, found, !compact);
    }

    pub(super) fn command_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project, c: &Command) {
        if let Some(op) = crate::backup::Operation::of(c) {
            return self.configuration_row(s, ui, p, c, op);
        }
        if let Some(set) = remote_commands::Continuous::of(c) {
            return self.continuous_row(ui, s, p, (c, set));
        }
        // The app runs this one itself, with all a run has.
        let app = remote_commands::runs_app(c);
        if remote_commands::builtin(c).is_some() && !app {
            return self.builtin_row(ui, s, p, c);
        }
        let pal = Palette::of(ui.ctx());
        let last = Last {
            run: s.command_runs.get(&c.id),
            on: None,
            panel: Panel::Here(c.id),
        };
        let running = last.running();
        let wide = run_slot::width(ui);
        let linked = c.linked_to.is_some();
        // The command line gives way to the buttons on the right.
        let (start, (stop, unlink, edit, delete)) = rows::command(
            ui,
            ("command", c.id),
            |ui, after| {
                let button = egui::Button::new(format!("▶ {}", c.label));
                let r = super::held::button(ui, !running, button);
                let r = said::named(r, &format!("Run {}", c.label));
                if !running {
                    tour::mark(ui, Target::Run, &r);
                }
                if linked {
                    super::tips::row_badge(
                        ui,
                        "Shared",
                        &c.label,
                        "Linked to a shared command: editing it changes every project that \
                             uses it.",
                    );
                }
                if let Some(chain) = &c.chain {
                    let what = super::chain_remote::runs_commands_of(&s.projects, p, chain);
                    super::tips::row_badge(ui, "Chain", &c.label, what);
                }
                if app {
                    let does = remote_commands::ENVIRONMENT_DESCRIPTION;
                    super::tips::row_badge(ui, "Built in", &c.label, does);
                }
                // None of the app's own travels, so nothing says it stays.
                if !app || remote_commands::runs_for_others(c) {
                    remote_box::kept_badge(ui, s, p, c);
                }
                let note = (c.created_on != Os::current() && !app).then(|| {
                    let text = format!("Made on {}", os_name(c.created_on));
                    RichText::new(text).small().color(pal.muted())
                });
                let behind = note.as_ref().map_or(0.0, |n| {
                    widgets::text_width(ui, n.clone()) + ui.spacing().item_spacing.x
                });
                let words = match &c.chain {
                    Some(chain) => Some(super::chain_editor::summary(chain)),
                    None => app.then(|| super::remote_rows::ENVIRONMENT_FINDS.to_string()),
                };
                if let Some(words) = words {
                    let look = |t: &str| RichText::new(t).color(pal.muted());
                    rows::script(ui, &words, look, behind, after);
                } else {
                    let look = |t: &str| mono(t).color(pal.muted());
                    rows::script(ui, &c.line, look, behind, after);
                }
                if let Some(n) = note {
                    rows::note(ui, n, after);
                }
                r.clicked()
            },
            |links| {
                let red = Some(pal.removed);
                let stop = run_slot::draw(links, &mut self.view.outputs, last, &c.label, wide);
                let row = crate::model::groups::Row::Here(c.id);
                self.history_button(links, s, p.id, row, &c.label, false);
                let unlink = links.pressed(linked, "Unlink", &c.label, None);
                let edit = links.pressed(true, "Edit", &c.label, None);
                let delete = links.pressed(true, "Delete", &c.label, red);
                (stop, unlink, edit, delete)
            },
        );
        if !c.description.is_empty() {
            let text = RichText::new(&c.description).small().color(pal.muted());
            ui.add(Label::new(text).wrap());
        }
        if let Some(n) = c.minimum_s {
            widgets::small_muted(
                ui,
                format!("Rate limit · {}", super::command_fields::rate(n)),
            );
        }
        if start {
            if let Some(chain) = &c.chain {
                let draft = super::chain_review::Draft::new(&s.projects, p, c.id, chain);
                self.view.sheet = Sheet::RunChain(draft);
            } else {
                self.request_run(p.id, c);
            }
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = if app {
                Sheet::PullFiles(super::pull_files::Draft::of(p.id, c))
            } else if let Some(chain) = &c.chain {
                Sheet::EditChain(super::chain_editor::Draft::edit(&s.projects, p, c, chain))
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
        output_panel(ui, &mut self.view, last, &c.label);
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
