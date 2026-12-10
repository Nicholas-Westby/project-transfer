//! The boxes a run sheet asks a command's input values in, one for each
//! input, each held to its input's type. What doesn't fit is said under
//! its box once the box is left, and under every box once Run was clicked;
//! the sheet then stays open instead of running.

use super::command_editor::named;
use super::preview_view::small_ticks;
use super::theme::Palette;
use super::widgets;
use crate::command_inputs::{self, Input};
use crate::input_types::{self, InputType, Kind, TEXT, TypedInput};
use egui::{Align, Label, Response, RichText, Role, TextEdit, Ui, WidgetInfo};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    /// What has been typed, by variable.
    pub typed: BTreeMap<String, String>,
    /// The first box has had the keyboard once, so typing can start at once.
    pub focused: bool,
    /// Run was clicked while a value didn't fit, so every such box says so.
    pub tried: bool,
    /// Bring the first box that doesn't fit into view, once: Run was just
    /// clicked, and a long sheet may have it out of sight.
    pub jump: bool,
}

/// Whose word a sheet's check is.
#[derive(Clone, Copy, Debug)]
pub enum Judge<'a> {
    /// This computer runs the command, in this folder once the project
    /// has one: what doesn't fit here does not run.
    Here(Option<&'a Path>),
    /// Another computer runs it and has the last word, so what this one
    /// can't judge is left to it.
    There,
}

impl Judge<'_> {
    fn check(self, kind: &InputType, value: &str) -> Result<(), String> {
        match self {
            Judge::Here(folder) => kind.check(value, folder),
            Judge::There => kind.check_asking(value),
        }
    }
}

/// Under a box whose type this computer would have to judge and can't.
const NOT_HERE: &str = "This version of Project Transfer can't tell what fits this, so the \
    command can't run here. Update Project Transfer on this computer.";

impl Values {
    /// Whether nothing is typed, so a stray click may close the sheet.
    pub fn blank(&self) -> bool {
        self.typed.values().all(|v| v.trim().is_empty())
    }

    /// A box for each input of `line`.
    pub fn boxes(&mut self, ui: &mut Ui, line: &str, types: &[TypedInput], judge: Judge) {
        // What no value gets past, said once above them all. Another
        // computer says so itself when it is the one that runs this.
        if let (Judge::Here(_), Some(why)) = (judge, input_types::unfit(types, line)) {
            ui.add_space(8.0);
            let said = small(ui, &why, Palette::of(ui.ctx()).removed);
            if std::mem::take(&mut self.jump) {
                said.scroll_to_me(Some(Align::Center));
            }
        }
        let types = read(types);
        for (n, input) in command_inputs::inputs(line).iter().enumerate() {
            let kind = input_types::type_of(types, &input.var);
            let value = self.typed.entry(input.var.clone()).or_default();
            let state = Shown {
                focus: n == 0 && !self.focused,
                tried: self.tried,
                jump: &mut self.jump,
            };
            value_box(ui, input, &kind, value, judge, state);
        }
        self.focused = true;
        self.jump = false;
    }

    /// The values to run with, or nothing while one doesn't fit its type.
    pub fn to_run(
        &mut self,
        line: &str,
        types: &[TypedInput],
        judge: Judge,
    ) -> Option<Vec<(String, String)>> {
        let values: Vec<(String, String)> = command_inputs::inputs(line)
            .into_iter()
            .map(|i| {
                let kind = input_types::type_of(read(types), &i.var);
                let typed = self.typed.get(&i.var).map_or("", |v| v.as_str());
                (i.var, as_sent(&kind, typed).to_string())
            })
            .collect();
        let stopped = match judge {
            Judge::Here(folder) => input_types::refusal(types, line, &values, folder).is_some(),
            Judge::There => input_types::asking_problem(types, line, &values).is_some(),
        };
        if stopped {
            (self.tried, self.jump) = (true, true);
            return None;
        }
        Some(values)
    }
}

/// The types a sheet holds its boxes to: none of them once they are more
/// than a computer reads, when every box takes what is typed as it is.
fn read(types: &[TypedInput]) -> &[TypedInput] {
    match input_types::too_many(types) {
        true => &[],
        false => types,
    }
}

/// What a box shows besides its value this frame.
struct Shown<'a> {
    /// Give it the keyboard.
    focus: bool,
    tried: bool,
    jump: &'a mut bool,
}

/// What is typed as the command gets it.
fn as_sent<'a>(kind: &InputType, typed: &'a str) -> &'a str {
    trimmed(typed, kind.several_lines())
}

/// A line break after a value comes with pasting; in a value of one
/// line, so do spaces around it.
pub(super) fn trimmed(typed: &str, several_lines: bool) -> &str {
    match several_lines {
        true => typed.trim_end(),
        false => typed.trim(),
    }
}

/// One input's box with what it takes under it, or what is wrong with
/// what it holds.
fn value_box(
    ui: &mut Ui,
    input: &Input,
    kind: &InputType,
    value: &mut String,
    judge: Judge,
    shown: Shown,
) {
    ui.add_space(8.0);
    widgets::muted(ui, &input.label);
    // Named by its variable, not its place, so a notice appearing above
    // it doesn't take away the keyboard mid-sentence.
    let id = ("run input", &input.var);
    let (r, leaving_says) = if kind.builtin_kind() == Some(Kind::Boolean) {
        (true_or_false(ui, &input.label, value), false)
    } else if kind.several_lines() {
        // A few lines high, for text such as release notes.
        let edit = TextEdit::multiline(value).id_salt(id).desired_rows(2);
        let r = widgets::field(ui, edit.desired_width(f32::INFINITY));
        named(&r, &input.label, value);
        (r, true)
    } else {
        let edit = TextEdit::singleline(value).id_salt(id);
        let r = widgets::field(ui, edit.desired_width(f32::INFINITY));
        named(&r, &input.label, value);
        (r, true)
    };
    if shown.focus {
        r.request_focus();
    }
    if *kind == InputType::builtin(TEXT) {
        return;
    }
    let pal = Palette::of(ui.ctx());
    let sent = as_sent(kind, value);
    // Not while it is being typed: half a date is not a mistake yet.
    let left = leaving_says && !r.has_focus() && !sent.is_empty();
    let wrong = match judge.check(kind, sent) {
        Ok(()) => None,
        // No value would fit, so there is no waiting for one.
        Err(_) if !kind.judged_here() => Some(NOT_HERE.to_string()),
        Err(_) if sent.is_empty() => shown.tried.then(|| kind.ask()),
        Err(why) => (shown.tried || left).then(|| capitalized(&why)),
    };
    let about = kind.described();
    match wrong {
        Some(why) => {
            let said = small(ui, &why, pal.removed);
            if std::mem::take(shown.jump) {
                said.scroll_to_me(Some(Align::Center));
                r.request_focus();
            }
            // In full now: the line that stood here said only part of it.
            if leaving_says && kind.judged_here() {
                ui.add(Label::new(small_ticks(&about, pal.muted())).wrap());
            }
        }
        // The two buttons already say all there is to choose from.
        None if !leaving_says => {}
        None => {
            ui.add(Label::new(small_ticks(&kind.hint(), pal.muted())).wrap())
                .on_hover_ui(|ui| {
                    ui.set_max_width(360.0);
                    ui.add(Label::new(small_ticks(&about, pal.ink)).wrap());
                });
        }
    }
}

fn small(ui: &mut Ui, text: &str, color: egui::Color32) -> Response {
    ui.add(Label::new(RichText::new(text).small().color(color)).wrap())
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The two values a true-or-false input takes, to click rather than type.
/// Neither is chosen at first: which one runs is for its user to say.
fn true_or_false(ui: &mut Ui, label: &str, value: &mut String) -> Response {
    ui.horizontal(|ui| {
        let mut first = None;
        for (word, shown) in [("true", "True"), ("false", "False")] {
            let chosen = value.as_str() == word;
            let r = ui.radio(chosen, shown);
            if r.clicked() {
                *value = word.to_string();
            }
            // Two inputs of this type would have two of each otherwise.
            let name = format!("{label}: {word}");
            r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, &name));
            first.get_or_insert(r);
        }
        first.expect("two were drawn")
    })
    .inner
}
