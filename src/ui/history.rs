//! A command's session history. Reveal one run's parameters or output at a
//! time, and hide the parameters when the window goes into the background.
use super::file_preview::Opened;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, Sheet, between, dialogs, focus, history_output, rows, said, widgets};
use crate::core::{Action, PastRun, UiState};
use crate::model::{ProjectId, groups::Row};
use egui::{TextStyle, Ui};
use uuid::Uuid;

mod entry;
use entry::entry;
pub(super) use entry::{date_time, head};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    project: ProjectId,
    row: Row,
    label: String,
    in_list: bool,
    /// The run whose inputs show, and which of its files show in place.
    reveal: Option<Uuid>,
    opened: Opened,
    /// The runs in the list. Newer ones wait for its user: each would push
    /// the rest down from under the pointer.
    listed: Vec<Uuid>,
    /// The run whose output shows, in a sheet of its own.
    output: Option<Uuid>,
    clearing: bool,
    /// The button just pressed gave way to another, which takes the
    /// keyboard from it.
    moved: bool,
}

impl Draft {
    /// How many of the runs `all` wait to be shown. None do where the list
    /// has nothing that they could move.
    fn waiting(&mut self, all: &[&PastRun]) -> usize {
        if !all.iter().any(|r| self.listed.contains(&r.id)) {
            self.list(all);
        }
        let waits = |r: &&&PastRun| !self.listed.contains(&r.id);
        all.iter().filter(waits).count()
    }

    fn list(&mut self, all: &[&PastRun]) {
        self.listed = all.iter().map(|r| r.id).collect();
    }
}

impl App {
    pub(super) fn history_button(
        &mut self,
        links: &mut rows::Links,
        s: &UiState,
        project: ProjectId,
        row: Row,
        label: &str,
        in_list: bool,
    ) {
        // Two projects can have a command of the same name there. The sheet
        // covers the page that says whose this one is, so it does itself.
        let whole = match row {
            Row::There(peer, id) => { s.remote_command((peer, project, id)) }
                .zip(s.peer(peer))
                .map(|(c, p)| format!("{} in {} on {}", c.label, c.project_name, p.peer.name)),
            Row::Here(_) => None,
        }
        .unwrap_or_else(|| label.into());
        let of = if in_list { &whole } else { label };
        let ran = s.history.recent(project, row).next().is_some();
        links.keep(widgets::text_width(links.ui, "History"), ran);
        let Some(b) = links.link(ran, "History", &format!("History of {of}"), None) else {
            return;
        };
        super::tour::mark(links.ui, super::tour::Target::History, &b);
        let tip = "See the runs since the app opened, with their inputs and output.";
        if b.tip(tip).clicked() {
            self.view.sheet = Sheet::History(Draft {
                project,
                row,
                label: whole,
                in_list,
                reveal: None,
                opened: Opened::default(),
                listed: Vec::new(),
                output: None,
                clearing: false,
                moved: false,
            });
        }
    }

    pub(super) fn history_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let mut all: Vec<_> = s.history.recent(d.project, d.row).collect();
        all.sort_by_key(|r| std::cmp::Reverse(r.at_ms));
        if !dialogs::in_front(ui) {
            d.reveal = None;
        }
        // Newer runs can take its place, or the room of what it printed.
        let shown = all.iter().position(|r| d.output == Some(r.id));
        if let Some(at) = shown.filter(|at| !all[*at].output.is_empty()) {
            let last = &mut self.view.copied_output;
            if history_output::sheet(ui, last, all[at], all.len() - at, &d.label) {
                (d.output, *last) = (None, None);
            }
            self.view.sheet = Sheet::History(d);
            return;
        }
        d.output = None;
        let r = dialogs::sheet(ui, ("run history", d.project, d.row), 540., true, |ui| {
            let compact = title(ui, "Run history", "for", &d.label);
            dialogs::sheet_text(ui, "Recent runs", |ui| {
                if compact {
                    ui.strong(&d.label);
                }
                if let Some(ends) = between::of_row(s, d.project, d.row) {
                    between::line(ui, &ends);
                }
                widgets::muted(
                    ui,
                    "Newest first. History clears when you quit. Inputs, files and output stay hidden until you show them.",
                );
                let mut keyboard = newer(ui, &mut d, &all);
                let mut apart = false;
                for (n, run) in all.iter().enumerate() {
                    if !d.listed.contains(&run.id) {
                        continue;
                    }
                    if std::mem::replace(&mut apart, true) {
                        ui.add_space(6.);
                    }
                    focus::keep(ui, run.id, |ui| {
                        ui.separator();
                        let first = entry(ui, run, all.len() - n, &mut d);
                        if let Some(first) = first.filter(|_| keyboard) {
                            first.request_focus();
                            keyboard = false;
                        }
                    });
                }
                if all.is_empty() {
                    widgets::muted(ui, "No runs left in this session.");
                }
            });
            ui.add_space(12.);
            dialogs::right_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = super::links::gap(ui);
                if !all.is_empty() {
                    // A button that is gone leaves the keyboard on nothing,
                    // and the next Tab would start at the top of the sheet.
                    let moved = std::mem::take(&mut d.moved);
                    if d.clearing {
                        let keep = ui.button("Keep history");
                        if moved {
                            keep.request_focus();
                        }
                        if keep.clicked() {
                            (d.clearing, d.moved) = (false, true);
                        }
                        if ui.button("Clear these runs").clicked() {
                            self.act(Action::ClearHistory(d.project, d.row));
                            return true;
                        }
                    } else {
                        let clear = widgets::quiet(ui, "Clear history", None);
                        if moved {
                            clear.request_focus();
                        }
                        if clear.clicked() {
                            (d.clearing, d.moved) = (true, true);
                        }
                    }
                }
                ui.button("Close").clicked()
            })
            .inner
        });
        self.view.sheet = match (r.dismissed || r.inner, d.in_list) {
            (true, true) => Sheet::RemoteCommands,
            (true, false) => Sheet::None,
            _ => Sheet::History(d),
        };
    }
}

/// The line over the list, which has its room from the start: the button
/// that lists the runs that began since. Returns whether the keyboard was
/// on it and has to go on to the list.
fn newer(ui: &mut Ui, d: &mut Draft, all: &[&PastRun]) -> bool {
    let waiting = d.waiting(all);
    let route = Palette::of(ui.ctx()).route;
    // As tall with the button on it as without.
    let tall = ui.text_style_height(&TextStyle::Button) + 2.0 * ui.spacing().button_padding.y;
    let line = |ui: &mut Ui| {
        ui.set_min_height(tall);
        if waiting == 0 {
            return;
        }
        let runs = widgets::plural(waiting as u64, "newer run", "newer runs");
        let r = widgets::quiet(ui, &format!("Show {runs}"), Some(route));
        said::polite(ui, &r);
        if r.clicked() {
            d.list(all);
        }
    };
    focus::watch(ui, "newer runs", |ui| ui.horizontal(line)).1
}

/// Titles a sheet `what`, such as "Run history", "for" or "of" the command
/// `label`. A long name or a short window leaves the command out, and it is
/// for the text under the title to name it: whether that is so.
pub(super) fn title(ui: &mut Ui, what: &str, of: &str, label: &str) -> bool {
    let compact = ui.ctx().content_rect().height() < 400. || label.chars().count() > 65;
    if compact {
        dialogs::sheet_title(ui, what);
    } else {
        dialogs::sheet_title(ui, &format!("{what} {of} {label}"));
    }
    compact
}
