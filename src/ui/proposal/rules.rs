//! Proposed ignore rules in their sheet: each on a line of its own that
//! says what it does here, with a box to leave it out. One that would
//! change nothing says why and has no box.

use super::super::ignoring::without_folder_name;
use super::super::theme::Palette;
use super::super::{said, tick_mark, widgets};
use super::Seen;
use super::item::Asked;
use super::parts::fact;
use crate::model::Project;
use crate::proposals::ignores::{Does, Review};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Label, TextStyle, Ui};

/// What is said of a rule before and after it.
fn around(does: Does) -> (&'static str, &'static str) {
    match does {
        Does::Adds => ("Ignore ", ""),
        Does::Removes => ("Stop ignoring ", ""),
        Does::HasIt => ("", " is on this project's list already"),
        Does::Everywhere => ("", " is ignored in every project already"),
        Does::NotThere => ("", " isn't on this project's list"),
    }
}

/// The app's words round another computer's `rule`, which is in mono, so
/// that no pattern can pass for a word of the app's.
fn line(ui: &Ui, does: Does, rule: &str, color: Color32) -> LayoutJob {
    let body = TextStyle::Body.resolve(ui.style());
    let mono = FontId::monospace(body.size - 1.0);
    let (before, after) = around(does);
    let mut job = LayoutJob::default();
    for (text, font) in [(before, &body), (rule, &mono), (after, &body)] {
        let mut f = TextFormat::simple(font.clone(), color);
        f.valign = egui::Align::Center;
        job.append(text, 0.0, f);
    }
    job
}

/// Each rule of the edit, and what they do together. While it waits, its
/// user leaves out the ones they untick.
pub fn rules(ui: &mut Ui, a: &Asked, seen: &mut Seen, at: usize, p: &Project, review: &Review) {
    let pal = Palette::of(ui.ctx());
    fact(ui, "Project", &p.name, false);
    widgets::muted(
        ui,
        "What transfers of this project leave out when they start on this computer. The rules \
         in Settings stay as they are.",
    );
    ui.add_space(2.0);
    let waiting = a.of.items[at].state.waiting();
    let without = seen.without.entry((a.id, at)).or_default();
    let folders: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
    for (n, (does, rule)) in review.lines.iter().enumerate() {
        ui.push_id(n, |ui| {
            let (before, after) = around(*does);
            let name = format!("{before}{rule}{after}");
            if !does.changes() || !waiting {
                let r = ui.add(Label::new(line(ui, *does, rule, pal.muted())).wrap());
                said::label(&r, &name);
                return;
            }
            let mut on = !without.contains(&n);
            tick_mark::grouped(ui, |ui| {
                let text = line(ui, *does, rule, pal.ink);
                let r = tick_mark::checkbox(ui, &mut on, text);
                said::checkbox(&r, on, &name);
                if r.changed() {
                    match on {
                        true => without.remove(&n),
                        false => without.insert(n),
                    };
                }
                if let Some(note) = note(*does, rule, &folders) {
                    tick_mark::choice_note(ui, note);
                }
            });
        });
    }
}

/// What a person may not see from the pattern alone.
fn note(does: Does, rule: &str, folders: &[&str]) -> Option<String> {
    if does != Does::Adds {
        return None;
    }
    if rule.chars().all(|c| matches!(c, '*' | '/')) {
        return Some("This leaves out every file, so transfers would carry nothing.".into());
    }
    let (name, _) = without_folder_name(rule, folders)?;
    Some(format!(
        "It starts with the folder name {name}, and paths start inside each project folder, so \
         it may match nothing."
    ))
}
