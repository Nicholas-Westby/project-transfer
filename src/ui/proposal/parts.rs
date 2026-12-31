//! The parts of a proposed command as its sheet shows them: each part with
//! its name, the inputs with their types and what each takes, and for a
//! change, what each part it changes is now and would be. What changes is
//! said in words and marked with a sign; its colour is only a second sign
//! of it. What the other computer wrote in its own words, a reason or a
//! description, is in a frame that says whose words they are. Where a
//! command would run, and what Pull files would give.

use super::super::theme::{self, Palette};
use super::super::{focus, said, scroll_pages, widgets};
use super::text;
use crate::command_inputs;
use crate::command_text::CommandText;
use crate::input_types;
use crate::model::Project;
use crate::proposals::fold::Reader;
use crate::remote_commands::Between;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Frame, Label, Margin, Stroke, TextStyle, Ui};
use std::path::Path;

fn format(ui: &Ui, color: Color32, mono: bool) -> TextFormat {
    let style = match mono {
        true => TextStyle::Monospace,
        false => TextStyle::Body,
    };
    let mut f = TextFormat::simple(style.resolve(ui.style()), color);
    f.valign = egui::Align::Center;
    f
}

/// "Project: Site": the part muted, its value in ink, read as one text.
pub fn fact(ui: &mut Ui, part: &str, value: &str, mono: bool) {
    let pal = Palette::of(ui.ctx());
    let mut job = LayoutJob::default();
    job.append(&format!("{part}: "), 0.0, format(ui, pal.muted(), false));
    job.append(value, 0.0, format(ui, pal.ink, mono));
    ui.add(Label::new(job).wrap());
}

/// A part of a command: as it is, or for a change to it, what it is now
/// and what it would be, each said.
pub fn part(ui: &mut Ui, name: &str, before: Option<&str>, after: &str) {
    match before {
        Some(before) if before != after => {
            changed(ui, name, "");
            let pal = Palette::of(ui.ctx());
            was_and_is(ui, ("-", "Before"), before, pal.removed);
            was_and_is(ui, ("+", "After"), after, pal.added);
        }
        _ => fact(ui, name, or_none(after), false),
    }
}

/// "Command text: changed, 3 lines before and 4 after": the name of a
/// part a change changes, said to change.
pub fn changed(ui: &mut Ui, name: &str, more: &str) {
    let pal = Palette::of(ui.ctx());
    let mut job = LayoutJob::default();
    job.append(&format!("{name}: "), 0.0, format(ui, pal.muted(), false));
    job.append("changed", 0.0, format(ui, pal.changed, false));
    job.append(more, 0.0, format(ui, pal.muted(), false));
    ui.add(Label::new(job).wrap());
}

fn was_and_is(ui: &mut Ui, (sign, word): (&str, &str), text: &str, color: Color32) {
    let pal = Palette::of(ui.ctx());
    let mut job = LayoutJob::default();
    job.append(
        &format!("{sign} {word}: "),
        12.0,
        format(ui, pal.muted(), true),
    );
    job.append(or_none(text), 0.0, format(ui, color, false));
    let r = ui.add(Label::new(job).wrap());
    said::label(&r, &format!("{word}: {}", or_none(text)));
}

fn or_none(text: &str) -> &str {
    match text.trim().is_empty() {
        true => "(none)",
        false => text,
    }
}

/// Words the other computer wrote, such as its reason: inside a frame
/// headed with whose they are, a group named so to a screen reader, so
/// that nothing in them can pass for the app's own words or close what
/// holds them.
pub fn theirs(ui: &mut Ui, whose: &str, add: impl FnOnce(&mut Ui)) {
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    let edge = theme::visuals::edge(&form, ui.ctx().pixels_per_point());
    ui.add_space(2.0);
    Frame::new()
        .stroke(Stroke::new(edge, pal.outline))
        .corner_radius(form.radius)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = widgets::small_muted(ui, whose);
            said::group(ui, &head);
            add(ui);
        });
    ui.add_space(2.0);
}

/// A description: the one another computer wrote in a frame of its own,
/// in full as `text::words` shows it, and for a change, the one the
/// command has now before it.
pub fn description(ui: &mut Ui, from: &str, before: Option<&str>, after: &str) {
    match before {
        Some(before) if before == after => {
            if !after.is_empty() {
                widgets::muted(ui, "Description, unchanged");
                let lines = text::folded(ui, after, Reader::Person);
                text::words(ui, &lines);
            }
        }
        Some(before) => {
            changed(ui, "Description", "");
            let lines = text::folded(ui, or_none(before), Reader::Person);
            widgets::muted(ui, "- Before, as it is on this computer");
            text::words(ui, &lines);
            theirs(ui, &format!("+ After: description from {from}"), |ui| {
                text::words(ui, &text::folded(ui, or_none(after), Reader::Person));
            });
        }
        None if after.is_empty() => {}
        None => theirs(ui, &format!("Description from {from}"), |ui| {
            text::words(ui, &text::folded(ui, after, Reader::Person));
        }),
    }
}

/// The inputs a command's text asks for, each with its type and what that
/// takes, and for a change that changes them, as they are now and would
/// be. `gone` names the types this computer's user made that are gone.
pub fn inputs(ui: &mut Ui, before: Option<&CommandText>, after: &CommandText, gone: &[String]) {
    let now = listed(after, gone);
    match before.map(|b| listed(b, &[])) {
        Some(was) if was != now => {
            changed(ui, "Inputs", "");
            let pal = Palette::of(ui.ctx());
            input_list(ui, ("- ", "Before"), &was, pal.removed);
            input_list(ui, ("+ ", "After"), &now, pal.added);
        }
        _ if now.is_empty() => fact(ui, "Inputs", "none", false),
        _ => input_list(ui, ("", "Inputs"), &now, Palette::of(ui.ctx()).ink),
    }
}

/// Each input of `text`: its variable, and its type and what that takes,
/// "Release tag. Text that fits the pattern v\d+, …".
fn listed(text: &CommandText, gone: &[String]) -> Vec<(String, String)> {
    let each = command_inputs::inputs(&text.line).into_iter().map(|i| {
        let kind = input_types::type_of(&text.types, &i.var);
        let name = kind.name();
        let says = match gone.contains(&name) {
            true => format!("{name}, which is gone from Settings on this computer."),
            false => kind.rule(),
        };
        (i.var, says)
    });
    each.collect()
}

fn input_list(ui: &mut Ui, (sign, word): (&str, &str), each: &[(String, String)], color: Color32) {
    widgets::muted(ui, format!("{sign}{word}:"));
    if each.is_empty() {
        let r = widgets::muted(ui, "(none)");
        said::label(&r, &format!("{word}: none"));
    }
    let set_in = Margin {
        left: 16,
        ..Margin::ZERO
    };
    Frame::new().inner_margin(set_in).show(ui, |ui| {
        for (var, says) in each {
            let mut job = LayoutJob::default();
            job.append(var, 0.0, format(ui, color, true));
            job.append(&format!(": {says}"), 0.0, format(ui, color, false));
            let r = ui.add(Label::new(job).wrap());
            said::label(&r, &format!("{word}, {var}: {says}"));
        }
    });
}

/// What Pull files would give `from`, and the folders it could copy.
pub fn pull_files(ui: &mut Ui, from: &str, p: &Project) {
    fact(ui, "Project", &p.name, false);
    fact(ui, "Files go", &Between::FromHere.said(from), false);
    widgets::caution(
        ui,
        &format!(
            "If you accept, {from} can copy every file in this project's folders from this \
             computer, including through a program. This includes files the ignore list leaves \
             out, even if it may not pull otherwise. It gets none of the commands and nothing \
             outside these folders, and it can't move them: only you choose where they are."
        ),
    );
    widgets::muted(ui, "Folders it could copy");
    folders(ui, p);
}

pub fn push_files(ui: &mut Ui, from: &str, p: &Project) {
    fact(ui, "Project", &p.name, false);
    fact(ui, "Files go", &Between::ToHere.said(from), false);
    widgets::caution(
        ui,
        &format!(
            "If you accept, {from} or a program on it can replace and delete files here. This includes scripts run by commands and files shared by other projects. Only allow computers you trust."
        ),
    );
    widgets::muted(ui, "Folders it could change");
    folders(ui, p);
}

fn folders(ui: &mut Ui, p: &Project) {
    for f in &p.folders {
        match &f.local_path {
            Some(path) => {
                let ink = Palette::of(ui.ctx()).ink;
                ui.label(widgets::mono(widgets::display_path(path)).color(ink));
            }
            None => {
                widgets::small_muted(
                    ui,
                    format!("{} has no folder on this computer yet.", f.name),
                );
            }
        }
    }
}

/// The folder the command would run in: the project's primary folder.
pub fn runs_in(ui: &mut Ui, p: &Project) {
    runs_at(ui, "Runs in", (&p.name, crate::chain::runs_in(p)));
}

/// The same after the words `lead`, for the project called `name`, whose
/// primary folder is at `place`.
pub fn runs_at(ui: &mut Ui, lead: &str, (name, place): (&str, Option<&Path>)) {
    match place {
        Some(path) => fact(ui, lead, &widgets::display_path(path), true),
        None => {
            widgets::muted(
                ui,
                format!(
                    "{lead}: {name}'s main folder, which has no place on this computer yet. It \
                     can't run until you choose one."
                ),
            );
        }
    }
}

pub fn groups(ui: &mut Ui, from: &str, lines: &[String]) {
    super::super::widgets::muted(
        ui,
        format!(
            "Only the layout on this computer changes. Moving a command doesn't let {from} run \
             it: scripts, permissions and chain steps stay the same."
        ),
    );
    theirs(ui, &format!("Group edits from {from}"), |ui| {
        for (i, line) in lines.iter().enumerate() {
            text::words(
                ui,
                &text::folded(ui, &format!("{}. {line}", i + 1), Reader::Person),
            );
        }
    });
}

/// A part's heading that takes the keyboard and does nothing with it, so
/// that after a decision the keyboard goes on to the next item, on
/// nothing a key would press. Ringed while it has the keyboard, as a
/// label shows no focus of its own.
pub fn heading(ui: &mut Ui, text: &str, focus: bool) {
    let under = theme::decor::reserve(ui);
    let words = egui::RichText::new(text).font(egui::FontId::new(15.0, theme::semibold()));
    let r = ui.add(Label::new(words).sense(egui::Sense::focusable_noninteractive()));
    said::heading(ui, &r, text, 2);
    scroll_pages::from_heading(&r);
    theme::decor::heading(ui, under, r.rect);
    if focus {
        r.request_focus();
    }
    let at = r.rect.expand(4.5);
    focus::note_as(ui, r.id, at, focus::Ring::Own);
    if r.has_focus() {
        let ring = Stroke::new(1.5, Palette::of(ui.ctx()).ink);
        let radius = theme::form(ui.ctx()).radius;
        ui.painter()
            .rect_stroke(at, radius, ring, egui::StrokeKind::Inside);
    }
}
