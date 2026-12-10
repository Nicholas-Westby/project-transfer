//! The dialog over a preview that adds a pattern to the ignore list, after
//! showing what it would leave out of this transfer, or of each project in
//! a batch.

use super::ignore_effect::{Effect, left_out};
use super::ignoring::{Suggestion, suggestions};
use super::preview::{Groups, file_count, group};
use super::preview_view::{self, Lists, ticks};
use super::theme::Palette;
use super::widgets::{self, plural};
use super::{App, dialogs, patterns};
use crate::core::{Action, UiState};
use crate::ignore_rules::{IgnoreSpec, Matcher, check, trim};
use crate::model::InstanceSettings;
use crate::transfer::Preview;
use egui::{Label, RichText, ScrollArea, TextEdit, Ui, WidgetInfo};

const WIDTH: f32 = 560.0;
const HINT: &str = "/exports/";

/// The previews a pattern is tried on: one transfer's, unnamed, or each
/// of a batch's projects, named.
pub(super) type Over<'a> = [(Option<&'a str>, &'a Preview)];

/// What a pattern changes in one preview, with its lines grouped for
/// drawing.
#[derive(Clone, Debug, PartialEq)]
struct Hit {
    name: Option<String>,
    effect: Effect,
    lines: Groups,
}

/// What a pattern changes in each preview it changes at all, or why it
/// can't be used.
type Found = Result<Vec<Hit>, String>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// The path it was opened from, inside its folder.
    picked: Option<String>,
    /// Patterns for that path, narrowest first.
    pub options: Vec<Suggestion>,
    pub pattern: String,
    /// Puts the cursor in the pattern field when the dialog opens blank.
    focus: bool,
    /// The pattern last worked out and what it leaves out, kept until the
    /// pattern changes: narrowing a large preview takes a moment.
    found: Option<(String, Found)>,
}

impl Draft {
    /// Opened from a line: its patterns, the narrowest one chosen.
    pub fn for_path(rel: &str, is_dir: bool) -> Draft {
        let options = suggestions(rel, is_dir);
        let pattern = options[0].pattern.clone();
        Draft {
            picked: Some(rel.to_string()),
            options,
            pattern,
            ..Default::default()
        }
    }

    /// Opened from "Ignore files…": nothing chosen yet.
    pub fn blank() -> Draft {
        Draft {
            focus: true,
            ..Default::default()
        }
    }

    /// What the pattern leaves out of the previews alongside this
    /// computer's list; None while the field is empty.
    fn found(&mut self, me: &InstanceSettings, over: &Over, peer: &str) -> Option<&Found> {
        let pattern = trim(&self.pattern);
        if pattern.is_empty() {
            return None;
        }
        if self.found.as_ref().is_none_or(|(was, _)| was != pattern) {
            let found = narrow(me, over, pattern, peer);
            self.found = Some((pattern.to_string(), found));
        }
        self.found.as_ref().map(|(_, found)| found)
    }
}

/// What this computer's list, with `pattern` added at its end, would
/// change in each preview.
fn narrow(me: &InstanceSettings, over: &Over, pattern: &str, peer: &str) -> Found {
    check(pattern)?;
    let mut spec = IgnoreSpec::from_settings(me);
    spec.patterns.push(pattern.to_string());
    let m = Matcher::new(&spec).map_err(|e| format!("{e:#}"))?;
    let hit = |&(name, p): &(Option<&str>, &Preview)| {
        let effect = left_out(p, &m);
        let touched = file_count(&effect.preview) > 0 || !effect.still_replaced.is_empty();
        touched.then(|| Hit {
            name: name.map(String::from),
            lines: group(&effect.preview, peer),
            effect,
        })
    };
    Ok(over.iter().filter_map(hit).collect())
}

impl App {
    /// The dialog, when one was opened over the previews `over`.
    pub(super) fn ignore_sheet(&mut self, ui: &mut Ui, s: &UiState, over: &Over, peer: &str) {
        let Some(mut d) = self.view.ignore.take() else {
            return;
        };
        let r = dialogs::sheet(ui, "ignore", WIDTH, true, |ui| {
            dialogs::sheet_title(ui, "Ignore files");
            // However many choices and matches there are, the buttons stay in
            // the window and the rest scrolls.
            let room = (ui.ctx().content_rect().height() - 240.0).max(160.0);
            let (ok, enter) = super::scroll::text(
                ui,
                "ignore",
                "Pattern and what it leaves out",
                ScrollArea::vertical()
                    .max_height(room)
                    .auto_shrink([false, true]),
                |ui| body(ui, s, over, peer, &mut d),
            )
            .inner;
            ui.add_space(6.0);
            widgets::small_muted(ui, "The ignore list in Settings applies to every project.");
            let answer = dialogs::button_row(ui, "Add to ignore list", false, ok);
            if enter && ok { Some(true) } else { answer }
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => {}
            (_, Some(true)) => self.act(Action::AddIgnore(trim(&d.pattern).to_string())),
            _ => self.view.ignore = Some(d),
        }
    }
}

/// The choices, the pattern and what it leaves out. Returns whether the
/// pattern can be added, and whether Enter was pressed in its field.
fn body(ui: &mut Ui, s: &UiState, over: &Over, peer: &str, d: &mut Draft) -> (bool, bool) {
    let pal = Palette::of(ui.ctx());
    // Only a batch names its previews.
    let these = if over.iter().any(|(name, _)| name.is_some()) {
        "these projects"
    } else {
        "this transfer"
    };
    if d.options.is_empty() {
        widgets::muted(
            ui,
            format!("Type a pattern to see which files of {these} it leaves out."),
        );
        ui.add_space(4.0);
        patterns::help(ui);
    } else {
        if let Some(path) = &d.picked {
            ui.label(widgets::mono(path).color(pal.muted()));
            ui.add_space(4.0);
        }
        for o in &d.options {
            if ui
                .radio(d.pattern == o.pattern, ticks(&o.label, pal.ink))
                .clicked()
            {
                d.pattern = o.pattern.clone();
            }
        }
    }
    ui.add_space(8.0);
    widgets::muted(ui, "Pattern");
    let r = widgets::field(
        ui,
        TextEdit::singleline(&mut d.pattern)
            .font(egui::TextStyle::Monospace)
            .hint_text(widgets::hint(HINT).monospace())
            .desired_width(f32::INFINITY),
    );
    let typed = d.pattern.clone();
    r.widget_info(|| {
        let mut info = WidgetInfo::text_edit(true, &typed, &typed, HINT);
        info.label = Some("Pattern".into());
        info
    });
    if std::mem::take(&mut d.focus) {
        r.request_focus();
    }
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(8.0);
    let ok = match d.found(&s.me, over, peer) {
        None => false,
        Some(Err(why)) => {
            widgets::error_text(ui, &format!("This pattern can't be used: {why}."));
            false
        }
        Some(Ok(hits)) => {
            leaves_out(ui, hits, these);
            true
        }
    };
    (ok, enter)
}

/// What a usable pattern leaves out of `these`, under each project's name
/// in a batch, and anything it would leave exposed.
fn leaves_out(ui: &mut Ui, hits: &[Hit], these: &str) {
    let pal = Palette::of(ui.ctx());
    for h in hits {
        for r in &h.effect.still_replaced {
            let what = if r.was_folder { "folder" } else { "file" };
            let by = r.by.strip_prefix("a ").unwrap_or(&r.by);
            let at = match &h.name {
                Some(name) => format!("In {name}, `{}`", r.rel),
                None => format!("`{}`", r.rel),
            };
            let warning = format!(
                "{at} would still be replaced: this pattern leaves out the {what} but not the \
                 {by} that takes its place. Choose one that matches both."
            );
            ui.add(Label::new(ticks(&warning, pal.removed)).wrap());
        }
    }
    let warned = hits.iter().any(|h| !h.effect.still_replaced.is_empty());
    match hits.iter().map(|h| file_count(&h.effect.preview)).sum() {
        // The warning above says why; the hint below would mislead.
        0 if warned => {}
        0 => {
            let none = format!(
                "Nothing in {these} matches. Paths start inside each project folder, and \
                 capital letters count."
            );
            ui.add(Label::new(RichText::new(none).color(pal.muted())).wrap());
        }
        n => {
            let files = plural(n, "file", "files");
            let says = format!("Leaves out {files} of {these}:");
            ui.label(RichText::new(says).color(pal.ink));
            for (i, h) in hits.iter().enumerate() {
                if file_count(&h.effect.preview) == 0 {
                    continue;
                }
                if let Some(name) = &h.name {
                    ui.add_space(4.0);
                    ui.label(RichText::new(name).strong().color(pal.ink));
                }
                // Every project's lists have the same titles.
                ui.push_id(i, |ui| {
                    preview_view::lists(ui, &h.effect.preview, &h.lines, Lists::Matches)
                });
            }
        }
    }
}
