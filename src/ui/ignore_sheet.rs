//! The dialog over a preview that adds a pattern to the ignore list, after
//! showing what it would leave out of this transfer, or of each project in
//! a batch.

use super::ignore_effect::{Effect, left_out};
use super::ignoring::{Suggestion, suggestions};
use super::preview::{Groups, file_count, group};
use super::preview_view::ticks;
use super::theme::Palette;
use super::widgets;
use super::{App, dialogs, patterns};
use crate::core::{Action, UiState};
use crate::ignore_rules::{Conditional, IgnoreSpec, Matcher, check, trim};
use crate::model::{InstanceSettings, ProjectId};
use crate::transfer::Preview;
use egui::{TextEdit, Ui, WidgetInfo};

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
    pub explain: Option<super::explain::Panel>,
    /// The path it was opened from, inside its folder.
    picked: Option<String>,
    /// Patterns for that path, narrowest first.
    pub options: Vec<Suggestion>,
    pub pattern: String,
    pub scope: Option<ProjectId>,
    pub alongside: Option<String>,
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
            let found = narrow(me, over, pattern, peer, self.scope);
            self.found = Some((pattern.to_string(), found));
        }
        self.found.as_ref().map(|(_, found)| found)
    }
}

/// What this computer's list, with `pattern` added at its end, would
/// change in each preview.
fn narrow(
    me: &InstanceSettings,
    over: &Over,
    pattern: &str,
    peer: &str,
    scope: Option<ProjectId>,
) -> Found {
    check(pattern)?;
    // Unchanged and ignored marker files aren't in these previews. The
    // active conditions have already pruned them. For a global addition
    // share one matcher across projects without their own patterns.
    let mut global = IgnoreSpec::from_settings(me);
    global.conditional.clear();
    let before_new = global.patterns.len();
    global.patterns.push(pattern.to_owned());
    let compile = |s: &IgnoreSpec| Matcher::new(s).map_err(|e| format!("{e:#}"));
    let mut common = None;
    let mut hits = Vec::new();
    for &(name, p) in over {
        let id = p.local_id();
        if scope.is_some_and(|only| id != only) {
            continue;
        }
        let effect = if let Some(list) = me
            .project_ignores
            .get(&id)
            .filter(|list| !list.patterns.is_empty())
        {
            let mut spec = global.clone();
            // A project rule comes last. A global rule precedes the project's list.
            let at = if scope.is_some() {
                before_new
            } else {
                spec.patterns.len()
            };
            spec.patterns.splice(at..at, list.patterns.iter().cloned());
            left_out(p, &compile(&spec)?)
        } else {
            let matcher = match &common {
                Some(m) => m,
                None => common.insert(compile(&global)?),
            };
            left_out(p, matcher)
        };
        let touched = file_count(&effect.preview) > 0 || !effect.still_replaced.is_empty();
        if touched {
            hits.push(Hit {
                name: name.map(String::from),
                lines: group(&effect.preview, peer),
                effect,
            });
        }
    }
    Ok(hits)
}

impl App {
    /// The dialog, when one was opened over the previews `over`.
    pub(super) fn ignore_sheet(&mut self, ui: &mut Ui, s: &UiState, over: &Over, peer: &str) {
        let Some(mut d) = self.view.ignore.take() else {
            return;
        };
        if let Some(panel) = &mut d.explain {
            if !panel.preview(ui, s, over, peer) {
                self.view.ignore = Some(d);
            }
            return;
        }
        let r = dialogs::sheet(ui, "ignore", WIDTH, true, |ui| {
            dialogs::sheet_title(ui, "Ignore files");
            // However many choices and matches there are, the buttons stay in
            // the window and the rest scrolls.
            let (ok, enter) = dialogs::sheet_text(ui, "Pattern and what it leaves out", |ui| {
                scope(ui, s, over, &mut d);
                body(ui, s, over, peer, &mut d)
            });
            let answer = dialogs::button_row(ui, "Add to ignore list", false, ok);
            if enter && ok { Some(true) } else { answer }
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => {}
            (_, Some(true)) => self.act(Action::AddIgnore {
                project: d.scope,
                pattern: trim(&d.pattern).to_string(),
                alongside: d.alongside,
            }),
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
        if d.scope.is_some() {
            "this project"
        } else {
            "these projects"
        }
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
        super::arrows::group(ui, |ui| {
            for o in &d.options {
                if ui
                    .radio(d.pattern == o.pattern, ticks(&o.label, pal.ink))
                    .clicked()
                {
                    d.pattern = o.pattern.clone();
                }
            }
        });
    }
    ui.add_space(8.0);
    let focus = ui
        .horizontal(|ui| {
            widgets::muted(ui, "Pattern");
            patterns::toggle(ui, &mut d.alongside)
        })
        .inner;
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
    let enter = patterns::alongside_field(ui, &mut d.alongside, focus)
        || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    ui.add_space(8.0);
    if let Some(name) = &d.alongside {
        if name.trim().is_empty() || d.pattern.trim().is_empty() {
            return (false, enter);
        }
        if let Err(why) = Conditional::new(&d.pattern, name).check() {
            widgets::error_text(ui, &why);
            return (false, enter);
        }
        // Unchanged or ignored marker files never appear in a preview.
        widgets::small_muted(
            ui,
            "Adding this rule scans both copies again. Review the updated preview before transferring.",
        );
        return (true, enter);
    }
    let ok = match d.found(&s.me, over, peer) {
        None => false,
        Some(Err(why)) => {
            widgets::error_text(ui, &format!("This pattern can't be used: {why}."));
            false
        }
        Some(Ok(hits)) => {
            matches::leaves_out(ui, hits, these);
            true
        }
    };
    (ok, enter)
}

mod matches;

fn scope(ui: &mut Ui, s: &UiState, over: &Over, d: &mut Draft) {
    let was = d.scope;
    super::arrows::group(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            widgets::muted(ui, "Apply to");
            for &(name, p) in over {
                let id = p.local_id();
                let label = name
                    .or_else(|| s.project(id).map(|p| p.name.as_str()))
                    .or_else(|| s.remote_projects.get(&id).map(|p| p.name.as_str()))
                    .unwrap_or("This project");
                if super::marks::choice(ui, d.scope == Some(id), format!("{label} only")).clicked()
                {
                    d.scope = Some(id);
                }
            }
            if super::marks::choice(ui, d.scope.is_none(), "All projects").clicked() {
                d.scope = None;
            }
        });
    });
    if was != d.scope {
        d.found = None;
    }
    ui.add_space(6.0);
}
