//! A command's session history. Reveal one run's parameters or output at a
//! time, and hide the parameters when the window goes into the background.
use super::proposal::text;
use super::run_status::tick;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, Sheet, between, dialogs, focus, history_output, rows, said, widgets};
use crate::core::{Action, Outcome, PastRun, UiState};
use crate::model::{ProjectId, groups::Row};
use crate::proposals::fold::Reader;
use crate::units::{run_clock, run_time};
use egui::{RichText, Ui};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    project: ProjectId,
    row: Row,
    label: String,
    in_list: bool,
    reveal: Option<Uuid>,
    /// The run whose output shows, in a sheet of its own.
    output: Option<Uuid>,
    clearing: bool,
    /// The button just pressed gave way to another, which takes the
    /// keyboard from it.
    moved: bool,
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
                    "Newest first. History clears when you quit. Inputs, file names and output stay hidden until you show them.",
                );
                ui.add_space(8.);
                for (n, run) in all.iter().enumerate() {
                    if n > 0 {
                        ui.add_space(6.);
                    }
                    // A newer run comes above the one that is being read.
                    focus::keep(ui, run.id, |ui| {
                        ui.separator();
                        entry(ui, run, all.len() - n, &mut d);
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

/// When `run` started, how it stands and how long it took.
pub(super) fn head(ui: &mut Ui, run: &PastRun) {
    let pal = Palette::of(ui.ctx());
    let (status, color) = match run.outcome {
        Outcome::Running => ("Running".into(), pal.route),
        Outcome::Stopped => ("Stopped".into(), pal.muted()),
        Outcome::Failed => ("Failed".into(), pal.removed),
        Outcome::TimedOut => ("Timed out".into(), pal.removed),
        Outcome::Exited(0) => ("Passed · Exit 0".into(), pal.added),
        Outcome::Completed => ("Completed".into(), pal.added),
        Outcome::Exited(code) => (format!("Failed · Exit {code}"), pal.removed),
    };
    let time = run.clock.read().map(|time| match run.outcome {
        Outcome::Running => run_clock(time),
        _ => run_time(time),
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(date_time(run.at_ms)).strong());
        ui.label(RichText::new(status).color(color));
        if let Some(time) = time {
            let said = widgets::small_muted(ui, time);
            if run.outcome == Outcome::Running {
                tick(ui, &said, &run.clock);
            }
        }
    });
}

/// The least room for who asked for a run beside its links.
const LEAST_SOURCE: f32 = 130.;

fn entry(ui: &mut Ui, run: &PastRun, n: usize, d: &mut Draft) {
    head(ui, run);
    let pal = Palette::of(ui.ctx());
    let of = format!("run {n} at {}", date_time(run.at_ms));
    let mut opened = false;
    let source = |ui: &mut Ui| _ = widgets::muted(ui, &run.source);
    let shows = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = super::links::gap(ui);
        if !run.parameters.is_empty() {
            let open = d.reveal == Some(run.id);
            let label = if open { "Hide inputs" } else { "Show inputs" };
            let b = said::named(
                widgets::quiet(ui, label, Some(pal.route)),
                &format!("{label} for {of}"),
            );
            said::expanded(&b, open);
            if let Some(show) =
                said::expansion(ui.ctx(), b.id).or_else(|| b.clicked().then_some(!open))
            {
                opened = show && !open;
                d.reveal = show.then_some(run.id);
            }
        } else if !run.truncated {
            widgets::small_muted(ui, "No inputs");
        }
        if !run.output.is_empty() {
            let show = widgets::quiet(ui, "Show output", Some(pal.route));
            if said::named(show, &format!("Show output for {of}")).clicked() {
                d.output = Some(run.id);
            }
        } else if run.outcome != Outcome::Running && !run.output.cut() {
            widgets::small_muted(ui, "No output");
        }
    };
    // Both go under a long name, not one of them.
    let row = rows::Ends::new(ui, ("run", run.id)).wrap();
    row.least(LEAST_SOURCE).show(ui, source, shows);
    if d.reveal == Some(run.id) {
        let inputs = egui::Frame::new()
            .fill(pal.field)
            .inner_margin(10)
            .corner_radius(5)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (var, value) in &run.parameters {
                    let line = format!("{var} = {value}");
                    text::words(ui, &text::folded(ui, &line, Reader::Person));
                }
            });
        if opened && inputs.response.rect.bottom() > ui.clip_rect().bottom() {
            inputs.response.scroll_to_me(Some(egui::Align::Min));
        }
    }
    if run.truncated {
        widgets::small_muted(
            ui,
            "Some inputs exceeded the history limit and were omitted.",
        );
    }
    if run.output.is_empty() && run.output.cut() {
        widgets::small_muted(ui, "Its output was dropped to make room for newer runs.");
    }
}

pub(super) fn date_time(ms: i64) -> String {
    let Ok(t) = OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000)) else {
        return "Unknown time".into();
    };
    let (t, zone) = match UtcOffset::local_offset_at(t) {
        Ok(offset) => (t.to_offset(offset), ""),
        Err(_) => (t, " UTC"),
    };
    format!(
        "{}  {:02}:{:02}:{:02}{zone}",
        t.date(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
