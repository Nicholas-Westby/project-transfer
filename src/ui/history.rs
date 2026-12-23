//! A command's session history. Reveal one run's parameters at a time,
//! and hide them when the window goes into the background.
use super::proposal::text;
use super::run_status::tick;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, Sheet, between, dialogs, said, widgets};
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
    clearing: bool,
    /// The button just pressed gave way to another, which takes the
    /// keyboard from it.
    moved: bool,
}

impl App {
    pub(super) fn history_button(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        project: ProjectId,
        row: Row,
        label: &str,
        in_list: bool,
    ) {
        if s.history.recent(project, row).next().is_none() {
            return;
        }
        let label = match row {
            Row::There(peer, id) if in_list => s
                .remote_commands
                .get(&peer)
                .and_then(|all| all.iter().find(|c| (c.project, c.id) == (project, id)))
                .map(|c| format!("{label} in {}", c.project_name)),
            _ => None,
        }
        .unwrap_or_else(|| label.into());
        let b = widgets::quiet(ui, "History", None)
            .tip("See recent runs and the inputs supplied since the app opened.");
        if said::named(b, &format!("History of {label}")).clicked() {
            self.view.sheet = Sheet::History(Draft {
                project,
                row,
                label,
                in_list,
                reveal: None,
                clearing: false,
                moved: false,
            });
        }
    }

    pub(super) fn history_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let mut all: Vec<_> = s.history.recent(d.project, d.row).collect();
        all.sort_by_key(|r| std::cmp::Reverse(r.at_ms));
        if !dialogs::in_front(ui) || !s.approvals.is_empty() {
            d.reveal = None;
        }
        let r = dialogs::sheet(ui, ("run history", d.project, d.row), 540., true, |ui| {
            let compact = ui.ctx().content_rect().height() < 400. || d.label.chars().count() > 65;
            if compact {
                dialogs::sheet_title(ui, "Run history");
            } else {
                dialogs::sheet_title(ui, &format!("Run history for {}", d.label));
            }
            dialogs::sheet_text(ui, "Recent runs", |ui| {
                if compact {
                    ui.strong(&d.label);
                }
                if let Some(ends) = between::of_row(s, d.project, d.row) {
                    between::line(ui, &ends);
                }
                widgets::muted(
                    ui,
                    "Newest first. History clears when you quit. Inputs and file names stay hidden until you show them.",
                );
                ui.add_space(8.);
                for (n, run) in all.iter().enumerate() {
                    ui.push_id(run.id, |ui| {
                        ui.separator();
                        entry(ui, run, all.len() - n, &mut d.reveal);
                        ui.add_space(6.);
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

fn entry(ui: &mut Ui, run: &PastRun, n: usize, reveal: &mut Option<Uuid>) {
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
    let when = date_time(run.at_ms);
    let time = run.clock.read().map(|time| match run.outcome {
        Outcome::Running => run_clock(time),
        _ => run_time(time),
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&when).strong());
        ui.label(RichText::new(status).color(color));
        if let Some(time) = time {
            let said = widgets::small_muted(ui, time);
            if run.outcome == Outcome::Running {
                tick(ui, &said, &run.clock);
            }
        }
    });
    let mut opened = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = super::links::gap(ui);
        widgets::muted(ui, &run.source);
        if !run.parameters.is_empty() {
            let open = *reveal == Some(run.id);
            let label = if open { "Hide inputs" } else { "Show inputs" };
            let b = said::named(
                widgets::quiet(ui, label, Some(pal.route)),
                &format!("{label} for run {n} at {when}"),
            );
            said::expanded(&b, open);
            if let Some(show) =
                said::expansion(ui.ctx(), b.id).or_else(|| b.clicked().then_some(!open))
            {
                opened = show && !open;
                *reveal = show.then_some(run.id);
            }
        } else if !run.truncated {
            widgets::small_muted(ui, "No inputs");
        }
    });
    if *reveal == Some(run.id) {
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
