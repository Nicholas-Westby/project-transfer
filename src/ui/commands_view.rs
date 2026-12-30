//! A project's commands: run, stop, read the output, add, edit, unlink,
//! delete. Under them come the ones the selected computer runs for this
//! one (`remote_rows`). The compact view shows their names alone
//! (`compact`).

use super::command_output::output_panel;
use super::input_values::Chosen;
use super::output_reveal::Panel;
use super::said;
use super::theme::Palette;
use super::tour::{self, Target};
use super::widgets::{self, mono};
use super::{
    App, Confirm, Sheet, add_command, command_editor, compact, deleted_row, first_result, focus,
    links, organize, remote_box, rows, run_sheet,
};
use crate::core::{Action, RunStatus, UiState};
use crate::model::{Command, CommandId, CommandView, Os, Project, ProjectId};
use egui::{Label, RichText, Ui};

impl App {
    pub(super) fn commands_section(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let mut list = organize::List::new(s, p);
        let order = list.order(s, p);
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
        let search = |ui: &mut Ui| {
            self.view.command_search.field(ui, p.id, "Search commands");
            // A folded command shows no output to hide.
            if !compact {
                super::command_search::collapse(ui, s, list.all(), &mut self.view.hidden_output);
            }
        };
        let view = compact::over_list(ui, s.me.command_view, search);
        self.set_command_view(view);
        list.filter(ui, &order, &self.view.command_search.query());
        ui.add_space(4.0);
        let found = self.view.command_search.enter.results(ui);
        let next = self.view.deleted.is_some().then(|| {
            let groups = order.groups.iter().map(|g| &g.rows);
            let rows = groups.chain([&order.loose]);
            let shown = rows.flat_map(|rows| list.visible(rows, order.alphabetical));
            let shown: Vec<_> = shown.map(|item| item.key()).collect();
            deleted_row::next(&mut self.view.deleted, ui, &shown)
        });
        let next = next.flatten();
        let mut draw = |ui: &mut Ui, items: Vec<organize::Item<'_>>| {
            // Room between two rows and none under the last, where a group's
            // box has its own.
            let mut apart = false;
            for item in items {
                if apart {
                    ui.add_space(6.0);
                }
                let row = |app: &mut App, ui: &mut Ui| match item {
                    organize::Item::Here(c) => app.command_row(ui, s, p, c),
                    organize::Item::There(peer, c) => app.remote_row(ui, s, peer, c, false),
                };
                let led = (next == Some(item.key())).then(|| first_result::before(ui));
                apart = match compact {
                    true => self.compact_row(ui, s, item, false, row),
                    false => {
                        focus::keep(ui, item.key(), |ui| row(self, ui));
                        true
                    }
                };
                self.view.command_search.enter.lead(ui, led, !compact);
            }
        };
        for (n, g) in order.groups.iter().enumerate() {
            let items = list.visible(&g.rows, order.alphabetical);
            if !items.is_empty() {
                organize::card(ui, g.color, false, |ui| {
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
        let enter = &mut self.view.command_search.enter;
        enter.lead(ui, found, !compact);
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
                remote_box::kept_badge(ui, s, p, c);
                let note = (c.created_on != Os::current()).then(|| {
                    let text = format!("Made on {}", os_name(c.created_on));
                    RichText::new(text).small().color(pal.muted())
                });
                let behind = note.as_ref().map_or(0.0, |n| {
                    widgets::text_width(ui, n.clone()) + ui.spacing().item_spacing.x
                });
                let after = behind + after;
                if let Some(chain) = &c.chain {
                    let summary = super::chain_editor::summary(chain);
                    let look = |t: &str| RichText::new(t).color(pal.muted());
                    rows::script(ui, &summary, look, after);
                } else {
                    rows::script(ui, &c.line, |t| mono(t).color(pal.muted()), after);
                }
                if let Some(n) = note {
                    rows::words(ui, n);
                }
                r.clicked()
            },
            |links| {
                let red = Some(pal.removed);
                let stop = links.pressed(running, "Stop", &c.label, red);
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
            self.view.sheet = if let Some(chain) = &c.chain {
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
