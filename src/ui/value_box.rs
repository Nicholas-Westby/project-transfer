//! One input's box on a run sheet, for a value that is typed or chosen
//! rather than files: what it takes, and what is wrong with what it holds.

use super::command_editor::named;
use super::input_values::{Judge, as_sent};
use super::preview_view::small_ticks;
use super::theme::Palette;
use super::widgets;
use crate::command_inputs::Input;
use crate::input_types::{InputType, Kind};
use egui::{Align, Label, Response, RichText, Role, TextEdit, Ui, WidgetInfo};

/// Under a box whose type this computer would have to judge and can't.
const NOT_HERE: &str = "This version of Project Transfer can't tell what fits this, so the \
    command can't run here. Update Project Transfer on this computer.";

/// What a box shows besides its value this frame.
pub(super) struct Shown<'a> {
    /// What it goes by, which starts with the caption over it.
    pub(super) name: &'a str,
    /// Give it the keyboard.
    pub(super) focus: bool,
    pub(super) tried: bool,
    /// What it holds is being typed in another box.
    pub(super) typing: bool,
    pub(super) jump: &'a mut bool,
}

/// One input's box with what it takes under it, or what is wrong with
/// what it holds. Its response distinguishes edits from values filled in.
pub(super) fn value_box(
    ui: &mut Ui,
    input: &Input,
    kind: &InputType,
    value: &mut String,
    judge: Judge,
    shown: Shown,
) -> Response {
    ui.add_space(8.0);
    let required = kind.needs_answer() == Some(true);
    caption(ui, &input.label, required);
    // Named by its variable, not its place, so a notice appearing above
    // it doesn't take away the keyboard mid-sentence.
    let id = ("run input", &input.var);
    let (r, leaving_says) = if kind.builtin_kind() == Some(Kind::Boolean) {
        (true_or_false(ui, shown.name, value), false)
    } else if kind.several_lines() {
        // A few lines high, for text such as release notes.
        let edit = TextEdit::multiline(value).id_salt(id).desired_rows(2);
        let r = widgets::field(ui, edit.desired_width(f32::INFINITY));
        named(&r, shown.name, value);
        (r, true)
    } else {
        let edit = TextEdit::singleline(value).id_salt(id);
        let r = widgets::field(ui, edit.desired_width(f32::INFINITY));
        named(&r, shown.name, value);
        (r, true)
    };
    if required {
        super::said::required(&r);
    }
    if shown.focus {
        r.request_focus();
    }
    let has_keyboard = r.has_focus();
    let pal = Palette::of(ui.ctx());
    let sent = as_sent(kind, value);
    // Not while it is being typed: half a date is not a mistake yet.
    let left = leaving_says && !has_keyboard && !shown.typing && !sent.is_empty();
    let wrong = match judge.check(kind, sent) {
        Ok(()) => None,
        // No value would fit, so there is no waiting for one.
        Err(_) if !kind.judged_here() && matches!(judge, Judge::Here(_)) => {
            Some(NOT_HERE.to_string())
        }
        Err(_) if sent.is_empty() => shown.tried.then(|| kind.ask()),
        Err(why) => (shown.tried || left).then(|| capitalized(&why)),
    };
    // Any text has no rule to read, only that there must be some, which
    // the words over the box say.
    let any_text = kind.builtin_kind() == Some(Kind::Text);
    let about = kind.described();
    match wrong {
        Some(why) => {
            let said = small(ui, &why, pal.removed);
            super::said::error_of(ui, &r, &said);
            if std::mem::take(shown.jump) {
                said.scroll_to_me(Some(Align::Center));
                r.request_focus();
            }
            // In full now: the line that stood here said only part of it.
            if leaving_says && kind.judged_here() && !any_text {
                ui.add(Label::new(small_ticks(&about, pal.muted())).wrap());
            }
        }
        // The two buttons already say all there is to choose from.
        None if !leaving_says || any_text => {}
        None => {
            #[allow(clippy::disallowed_methods)] // in full as text once a value doesn't fit
            ui.add(Label::new(small_ticks(&kind.hint(), pal.muted())).wrap())
                .on_hover_ui(|ui| {
                    ui.set_max_width(360.0);
                    ui.add(Label::new(small_ticks(&about, pal.ink)).wrap());
                });
        }
    }
    r
}

/// The words over an input's box: what it is called, and whether it must
/// have an answer.
pub(super) fn caption(ui: &mut Ui, label: &str, required: bool) {
    let shown = match required {
        true => format!("{label} (required)"),
        false => label.to_string(),
    };
    widgets::muted(ui, shown);
}

pub(super) fn small(ui: &mut Ui, text: &str, color: egui::Color32) -> Response {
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
fn true_or_false(ui: &mut Ui, name: &str, value: &mut String) -> Response {
    super::arrows::row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = super::links::gap(ui);
        let mut first = None;
        let mut picked = false;
        for (word, shown) in [("true", "True"), ("false", "False")] {
            let chosen = value.as_str() == word;
            let r = super::tick_mark::radio(ui, chosen, shown);
            if r.clicked() {
                *value = word.to_string();
                picked = true;
            }
            // Two inputs of this type would have two of each otherwise.
            let name = format!("{name}: {word}");
            r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, &name));
            // On each: nothing round the two of them is said.
            super::said::required(&r);
            first.get_or_insert(r);
        }
        let mut r = first.expect("two were drawn");
        if picked {
            r.mark_changed();
        }
        r
    })
}
