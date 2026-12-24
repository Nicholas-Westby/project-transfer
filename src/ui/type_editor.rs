//! The sheet over Settings that makes or changes a type of input: its
//! name, the pattern values must fit, a tick for each thing a pattern
//! alone leaves open, the examples shown to whoever fills a value in, and
//! a box to try values in.

use super::command_fields::named;
use super::preview_view::small_ticks;
use super::theme::Palette;
use super::tick_mark;
use super::{dialogs, input_values, links, widgets};
use crate::input_types::{CustomType, Flaw, InputTypeId, Part};
use egui::{Label, RichText, TextEdit, TextStyle, Ui};

#[derive(Clone, Debug, PartialEq)]
pub struct TypeDraft {
    pub id: InputTypeId,
    pub name: String,
    pub pattern: String,
    pub ignore_case: bool,
    pub several_lines: bool,
    pub allow_empty: bool,
    /// Values that fit, and values that don't, one on each line.
    pub fits: String,
    pub misfits: String,
    /// A value to try against the type as it stands.
    pub trial: String,
    /// The type as it was when this opened; nothing for a new one.
    pub was: Option<CustomType>,
    /// Its button was clicked with something left to fix, so what is
    /// still missing is said too.
    pub tried: bool,
    /// The name has had the keyboard once, so typing can start at once.
    pub focused: bool,
}

/// What the editor's buttons asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Keep,
    Cancel,
}

impl TypeDraft {
    pub fn new() -> TypeDraft {
        TypeDraft::over(
            CustomType {
                id: InputTypeId::new_v4(),
                name: String::new(),
                pattern: String::new(),
                ignore_case: false,
                several_lines: false,
                allow_empty: false,
                valid: Vec::new(),
                invalid: Vec::new(),
            },
            None,
        )
    }

    pub fn of(t: &CustomType) -> TypeDraft {
        TypeDraft::over(t.clone(), Some(t.clone()))
    }

    fn over(t: CustomType, was: Option<CustomType>) -> TypeDraft {
        TypeDraft {
            id: t.id,
            name: t.name,
            pattern: t.pattern,
            ignore_case: t.ignore_case,
            several_lines: t.several_lines,
            allow_empty: t.allow_empty,
            fits: t.valid.join("\n"),
            misfits: t.invalid.join("\n"),
            trial: String::new(),
            was,
            tried: false,
            focused: false,
        }
    }

    /// The type as it would be saved.
    pub fn built(&self) -> CustomType {
        let lines = |text: &str| text.lines().map(str::to_string).collect();
        CustomType {
            id: self.id,
            name: self.name.clone(),
            pattern: self.pattern.clone(),
            ignore_case: self.ignore_case,
            several_lines: self.several_lines,
            allow_empty: self.allow_empty,
            valid: lines(&self.fits),
            invalid: lines(&self.misfits),
        }
        .tidied()
    }

    /// Whether nothing was typed or ticked since it opened, so closing it
    /// loses nothing.
    pub fn untouched(&self) -> bool {
        let opened = match &self.was {
            Some(t) => TypeDraft::of(t),
            None => TypeDraft {
                id: self.id,
                ..TypeDraft::new()
            },
        };
        self.built() == opened.built()
    }

    /// The type if nothing is left to fix; otherwise what is missing is
    /// said from now on.
    pub fn finished(&mut self, others: &[CustomType]) -> Option<CustomType> {
        let built = self.built();
        if built.flaws(others).is_empty() {
            return Some(built);
        }
        self.tried = true;
        None
    }
}

impl Default for TypeDraft {
    fn default() -> TypeDraft {
        TypeDraft::new()
    }
}

/// The editor as a sheet. `others` are the types beside it, whose names
/// it can't take.
pub(super) fn sheet(ui: &Ui, d: &mut TypeDraft, others: &[CustomType]) -> Option<Done> {
    let (title, confirm) = match d.was {
        Some(_) => ("Edit input type", "Save type"),
        None => ("New input type", "Add type"),
    };
    // What was typed isn't lost to a stray click outside or Escape.
    let r = dialogs::sheet(ui, "input_type", 560.0, d.untouched(), |ui| {
        dialogs::sheet_title(ui, title);
        dialogs::sheet_body(ui, |ui| fields(ui, d, others));
        dialogs::button_row(ui, confirm, false, true)
    });
    match (r.dismissed, r.inner) {
        (true, _) | (_, Some(false)) => Some(Done::Cancel),
        (_, Some(true)) => Some(Done::Keep),
        _ => None,
    }
}

fn fields(ui: &mut Ui, d: &mut TypeDraft, others: &[CustomType]) {
    let muted = Palette::of(ui.ctx()).muted();
    let flaws = d.built().flaws(others);
    let mono = TextStyle::Monospace;

    widgets::muted(ui, "Name");
    let r = widgets::field(ui, TextEdit::singleline(&mut d.name).desired_width(320.0));
    named(&r, "Name of the type", &d.name);
    if !std::mem::replace(&mut d.focused, true) {
        r.request_focus();
    }
    say(ui, &flaws, Part::Name, d.tried);

    ui.add_space(6.0);
    widgets::muted(ui, "Pattern");
    let edit = TextEdit::singleline(&mut d.pattern).font(mono.clone());
    let r = widgets::field(ui, edit.desired_width(f32::INFINITY));
    named(&r, "Pattern", &d.pattern);
    say(ui, &flaws, Part::Pattern, d.tried);
    let help = "A regular expression that the whole of a value has to fit. `[A-Z]` is one \
                capital letter, `\\d` one digit, `{4}` four of what comes before it, `+` one or \
                more, `?` none or one, `(a|b)` either, and `.` any character.";
    ui.add(Label::new(small_ticks(help, muted)).wrap());

    ui.add_space(6.0);
    let case = match d.ignore_case {
        true => "`a` in the pattern takes `a` and `A`.",
        false => "`a` in the pattern takes `a`, not `A`.",
    };
    tick(ui, &mut d.ignore_case, "Ignore upper and lower case", case);
    let lines = match d.several_lines {
        true => "Each line has to fit the pattern on its own.",
        false => "A value with more than one line doesn't fit.",
    };
    tick(ui, &mut d.several_lines, "Allow several lines", lines);
    let empty = match d.allow_empty {
        true => "An empty value fits, whatever the pattern.",
        false => "An empty value doesn't fit, whatever the pattern.",
    };
    tick(ui, &mut d.allow_empty, "Allow an empty value", empty);

    ui.add_space(6.0);
    widgets::muted(ui, "Values that fit, one on each line");
    let edit = TextEdit::multiline(&mut d.fits).font(mono.clone());
    let r = widgets::field(ui, edit.desired_rows(2).desired_width(f32::INFINITY));
    named(&r, "Values that fit", &d.fits);
    say(ui, &flaws, Part::Fits, d.tried);
    widgets::small_muted(
        ui,
        "Whoever fills the input in sees these, the first one right under the box.",
    );

    ui.add_space(6.0);
    widgets::muted(ui, "Values that don't fit, one on each line (optional)");
    let edit = TextEdit::multiline(&mut d.misfits).font(mono.clone());
    let r = widgets::field(ui, edit.desired_rows(2).desired_width(f32::INFINITY));
    named(&r, "Values that don't fit", &d.misfits);
    say(ui, &flaws, Part::Misfits, d.tried);

    ui.add_space(6.0);
    widgets::muted(ui, "Try a value");
    let edit = match d.several_lines {
        true => TextEdit::multiline(&mut d.trial).desired_rows(2),
        false => TextEdit::singleline(&mut d.trial),
    };
    let r = widgets::field(ui, edit.font(mono).desired_width(f32::INFINITY));
    named(&r, "Try a value", &d.trial);
    tried_value(ui, d);
}

/// A tick with what it means, as it stands, beside it.
fn tick(ui: &mut Ui, on: &mut bool, label: &str, means: &str) {
    let muted = Palette::of(ui.ctx()).muted();
    ui.horizontal_wrapped(|ui| {
        tick_mark::checkbox(ui, on, label);
        links::room(ui);
        ui.add(Label::new(small_ticks(means, muted)).wrap());
    });
}

/// What is wrong with one part of the type, under that part. What is only
/// not filled in yet is left unsaid until its button was tried.
fn say(ui: &mut Ui, flaws: &[Flaw], part: Part, tried: bool) {
    let removed = Palette::of(ui.ctx()).removed;
    for f in flaws.iter().filter(|f| f.part == part) {
        if !f.missing || tried {
            ui.add(Label::new(RichText::new(&f.say).small().color(removed)).wrap());
        }
    }
}

/// Whether the value being tried fits the type as it stands. Tried as a
/// run sheet sends it: without the spaces around a value of one line.
fn tried_value(ui: &mut Ui, d: &TypeDraft) {
    let pal = Palette::of(ui.ctx());
    let built = d.built();
    if built.pattern.is_empty() || !built.readable() {
        widgets::small_muted(ui, "Values can be tried once the pattern can be read.");
        return;
    }
    let trial = input_values::trimmed(&d.trial, built.several_lines);
    let fits = built.check(trial);
    let (said, color) = match (trial.is_empty(), fits) {
        (true, Ok(())) => ("An empty value fits.".to_string(), pal.muted()),
        (true, Err(_)) => ("An empty value doesn't fit.".to_string(), pal.muted()),
        (false, Ok(())) => ("This value fits.".to_string(), pal.added),
        (false, Err(why)) => (
            format!("This value doesn't fit. {why}").trim().to_string(),
            pal.removed,
        ),
    };
    ui.add(Label::new(RichText::new(said).small().color(color)).wrap());
}
