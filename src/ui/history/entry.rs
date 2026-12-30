//! One run in the history of its command: when it began, how it went, who
//! asked for it, and what was supplied, once its user asks for that.

use super::Draft;
use crate::core::{Outcome, PastRun};
use crate::proposals::fold::Reader;
use crate::ui::proposal::text;
use crate::ui::run_status::tick;
use crate::ui::theme::Palette;
use crate::ui::{links, rows, said, widgets};
use crate::units::{run_clock, run_time};
use egui::{Response, RichText, Ui};
use time::{OffsetDateTime, UtcOffset};

/// When `run` started, how it stands and how long it took.
pub(in crate::ui) fn head(ui: &mut Ui, run: &PastRun) {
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

/// Draws `run`, and returns the first of its buttons.
pub(super) fn entry(ui: &mut Ui, run: &PastRun, n: usize, d: &mut Draft) -> Option<Response> {
    head(ui, run);
    let pal = Palette::of(ui.ctx());
    let of = format!("run {n} at {}", date_time(run.at_ms));
    let mut opened = false;
    let mut first = None;
    let source = |ui: &mut Ui| _ = widgets::muted(ui, &run.source);
    let shows = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = links::gap(ui);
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
            first = Some(b);
        } else if !run.truncated {
            widgets::small_muted(ui, "No inputs");
        }
        if !run.output.is_empty() {
            let show = widgets::quiet(ui, "Show output", Some(pal.route));
            let show = said::named(show, &format!("Show output for {of}"));
            if show.clicked() {
                d.output = Some(run.id);
            }
            first.get_or_insert(show);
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
    first
}

pub(in crate::ui) fn date_time(ms: i64) -> String {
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
