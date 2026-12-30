//! The ignore list's pattern fields, and the help that says how patterns
//! match.

use super::ignoring::without_folder_name;
use super::preview_view::ticks;
use super::said;
use super::theme::Palette;
use super::{focus, links, rows, widgets};
use crate::ignore_rules::{Conditional, ProjectIgnores, alike, check, trim};
use egui::{Grid, Label, RichText, Ui};
mod entry;
use entry::field;

/// One of each kind of pattern people need, the anchored kind last.
const EXAMPLES: &[(&str, &str)] = &[
    ("*.log", "Every file ending in .log"),
    ("exports/", "Every folder named exports, at any depth"),
    ("/notes.txt", "notes.txt at the top of each project folder"),
    (
        "/src/tmp/",
        "The folder src/tmp, from the top of each project folder",
    ),
];

/// How patterns match, and the rule people trip over: a path starts inside
/// the project folder, not with its name.
pub(super) fn help(ui: &mut Ui) {
    let pal = Palette::of(ui.ctx());
    Grid::new("pattern_help")
        .num_columns(2)
        .spacing([16.0, 2.0])
        .show(ui, |ui| {
            for (pattern, what) in EXAMPLES {
                ui.label(widgets::mono(*pattern).color(pal.ink));
                // Nothing in a grid wraps by itself.
                let what = RichText::new(*what).small().color(pal.muted());
                ui.add(Label::new(what).wrap());
                ui.end_row();
            }
        });
    widgets::small_muted(
        ui,
        "Paths start inside each project folder: leave out the folder's own name, and put / \
         between names, even on Windows.",
    );
}

pub(super) fn guide(ui: &mut Ui) {
    focus::collapsing(ui, egui::CollapsingHeader::new("Pattern guide"), |ui| {
        help(ui);
        widgets::small_muted(
            ui,
            "You can also ignore files straight from a transfer's preview.",
        );
    });
}

/// Entries common to both scopes and to Always include.
fn existing(ui: &mut Ui, list: &mut Vec<String>, folders: &[&str], scope: &str) {
    let pal = Palette::of(ui.ctx());
    let mut remove = None;
    let mut fix = None;
    for (i, pat) in list.iter().enumerate() {
        let (_, clicked) = rows::Ends::new(ui, (scope, "pattern", i)).wrap().show(
            ui,
            |ui| ui.label(widgets::mono(pat).color(pal.ink)),
            |ui| {
                said::named(
                    widgets::quiet(ui, "Remove", Some(pal.removed)),
                    &format!("Remove {pat}"),
                )
                .clicked()
            },
        );
        if clicked {
            remove = Some(i);
        }
        if let Some((name, fixed)) = without_folder_name(pat, folders) {
            ui.horizontal_wrapped(|ui| {
                let why = format!(
                    "Starts with the folder name `{name}`, but paths start inside each project \
                     folder."
                );
                ui.label(ticks(&why, pal.changed));
                let change = format!("Change to {fixed}");
                links::room(ui);
                // By a name: the reason takes an id for each of its lines.
                rows::room_for(ui, widgets::text_width(ui, &change));
                let add = |ui: &mut Ui| widgets::quiet(ui, &change, Some(pal.route));
                if focus::keep(ui, (scope, "change", i), add).clicked() {
                    fix = Some((i, fixed));
                }
            });
        }
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if let Some((i, fixed)) = fix {
        if list.contains(&fixed) {
            list.remove(i);
        } else {
            list[i] = fixed;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Editor {
    pub focus_condition: bool,
    pub explain: super::explain::Panel,
    pub list: ProjectIgnores,
    pub pattern: String,
    pub alongside: Option<String>,
}

impl Editor {
    pub(super) fn show(&mut self, ui: &mut Ui, folders: &[&str], global: bool) {
        widgets::section(
            ui,
            if global {
                "Your patterns"
            } else {
                "Additional patterns"
            },
        );
        existing(ui, &mut self.list.patterns, folders, "ignore");
        let pal = Palette::of(ui.ctx());
        let mut index = 0;
        self.list.conditional.retain(|rule| {
            if global && rule.built_in() {
                return true;
            }
            index += 1;
            let name = format!("Remove {} alongside {}", rule.pattern, rule.alongside);
            let (_, remove) = rows::Ends::new(ui, ("conditional", index)).wrap().show(
                ui,
                |ui| {
                    ui.label(ticks(
                        &format!("`{}` alongside `{}`", rule.pattern, rule.alongside),
                        pal.ink,
                    ))
                },
                |ui| said::named(widgets::quiet(ui, "Remove", Some(pal.removed)), &name).clicked(),
            );
            !remove
        });
        ui.add_space(4.0);
        // Enter still adds a normal pattern directly. The second field
        // takes no space until a condition is requested.
        let (r, submit) = self.input(ui, self.ready() == Ok(true));
        // Read after the fields take this frame's typing, so what is typed
        // and entered in one frame is checked, and added.
        match self.ready() {
            Err(why) => {
                widgets::error_text(ui, &why);
            }
            Ok(true) if submit => {
                self.add();
                r.request_focus();
            }
            // Save stays off meanwhile, and nothing else here says why.
            Ok(false) if self.alongside.is_some() && !self.blank() => {
                widgets::small_muted(
                    ui,
                    "Fill in both fields to add this rule, or remove the condition.",
                );
            }
            _ => {}
        }
    }

    /// Also used by the project's Save button, so a last pattern still
    /// in the field isn't lost.
    pub(super) fn ready(&self) -> Result<bool, String> {
        let pattern = trim(&self.pattern);
        if pattern.is_empty() {
            return Ok(false);
        }
        if let Some(name) = &self.alongside {
            if name.trim().is_empty() {
                return Ok(false);
            }
            let rule = Conditional::new(pattern, name);
            rule.check()?;
            if self.list.conditional.iter().any(|r| r.alike(&rule)) {
                return Err("This rule is already on the list.".into());
            }
        } else {
            check(pattern).map_err(|e| format!("This pattern can't be used: {e}."))?;
            if self.list.patterns.iter().any(|p| alike(p, pattern)) {
                return Err("This pattern is already on the list.".into());
            }
        }
        Ok(true)
    }

    pub(super) fn can_save(&self) -> bool {
        self.blank() || self.ready() == Ok(true)
    }

    /// Nothing typed, with a condition asked for or not: nothing to add.
    fn blank(&self) -> bool {
        let unnamed = |name: &String| name.trim().is_empty();
        self.pattern.trim().is_empty() && self.alongside.as_ref().is_none_or(unnamed)
    }

    pub(super) fn add(&mut self) {
        let pattern = trim(&self.pattern);
        let condition = self.alongside.take();
        match condition {
            _ if pattern.is_empty() => {}
            Some(name) => self.list.conditional.push(Conditional::new(pattern, &name)),
            None => self.list.patterns.push(pattern.to_string()),
        }
        self.pattern.clear();
    }
}

pub(super) fn toggle(ui: &mut Ui, alongside: &mut Option<String>) -> bool {
    let label = if alongside.is_some() {
        "Remove condition"
    } else {
        "Add condition"
    };
    let pal = Palette::of(ui.ctx());
    links::room(ui);
    if widgets::quiet(ui, label, Some(pal.route)).clicked() {
        *alongside = alongside.is_none().then(String::new);
        return alongside.is_some();
    }
    false
}

pub(super) fn alongside_field(ui: &mut Ui, alongside: &mut Option<String>, focus: bool) -> bool {
    let Some(name) = alongside else { return false };
    let r = ui
        .horizontal_wrapped(|ui| {
            widgets::muted(ui, "Only alongside");
            field(ui, name, "Only alongside, file name pattern", "*.csproj")
        })
        .inner;
    if focus {
        r.request_focus();
    }
    widgets::small_muted(
        ui,
        "A matching file in the same folder on either computer activates this rule.",
    );
    widgets::entered(ui, &r)
}

pub(super) fn includes(ui: &mut Ui, list: &mut Vec<String>, draft: &mut String, folders: &[&str]) {
    widgets::section(ui, "Always include");
    existing(ui, list, folders, "include");
    let ready = |draft: &str, list: &[String]| {
        let pattern = trim(draft).to_string();
        let problem = check(&pattern).err();
        let ok = !pattern.is_empty() && problem.is_none() && !list.contains(&pattern);
        (pattern, problem, ok)
    };
    let (.., was_ok) = ready(draft, list);
    let (r, clicked) = rows::Ends::new(ui, "add include").least(120.).show(
        ui,
        |ui| field(ui, draft, "New always include pattern", ".env.example"),
        |ui| {
            ui.add_enabled(was_ok, egui::Button::new("Add to always include"))
                .clicked()
        },
    );
    // Read after the field takes this frame's typing, so a pattern typed
    // and entered in one frame still counts.
    let (pattern, problem, ok) = ready(draft, list);
    if ok && (clicked || widgets::entered(ui, &r)) {
        list.push(pattern);
        draft.clear();
        r.request_focus();
    }
    if let Some(why) = problem {
        widgets::error_text(ui, &format!("This pattern can't be used: {why}."));
    }
}
