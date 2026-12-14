//! What is chosen for each step of a chain in its editor: the command, when
//! it runs and how often. Each choice reads as a sentence where it stands,
//! and the menu it opens says what each of the others would do.

use super::chain_editor::{Limits, Path};
use super::theme::Palette;
use super::tips::Tips as _;
use super::{links, marks, menu, said, widgets};
use crate::chain::{Before, MAX_TIMES, MAX_WAIT_S, Repeat, Until, When, eligible};
use crate::model::{CommandId, Project};
use crate::units::count;
use egui::{Atom, Button, IdSalt, Response, RichText, TextEdit, Ui, vec2};

const ONCE: &str = "Runs once";

/// A button that opens a menu, with the mark of one at its end.
fn dropdown(ui: &mut Ui, text: RichText, framed: bool) -> Response {
    let muted = Palette::of(ui.ctx()).muted();
    let mark = Atom::custom(IdSalt::new("chain chevron"), vec2(9.0, 7.0));
    let button = Button::new((text, mark)).truncate();
    let r = match framed {
        true => ui.add(button),
        false => links::frameless(ui, button),
    };
    let pad = match framed {
        true => ui.spacing().button_padding.x,
        false => 0.0,
    };
    let at = egui::pos2(r.rect.right() - pad - 3.5, r.rect.center().y);
    widgets::chevron(ui, at, true, muted);
    r
}

/// When a step runs, on the line above it. `tag` names the step.
pub(super) fn when(ui: &mut Ui, when: &mut When, before: Before, in_group: bool, tag: &str) {
    let words = when.said(before, in_group);
    let text = RichText::new(&words)
        .small()
        .color(Palette::of(ui.ctx()).muted());
    let r = said::named(dropdown(ui, text, false), &format!("{words} for {tag}"));
    let chosen = When::ALL.iter().position(|option| option == when);
    menu::under(&r, &format!("When {tag} runs"))
        .width(330.0)
        .start(chosen.unwrap_or_default())
        .show(|ui| {
            for option in When::ALL {
                let text = option.said(before, in_group);
                if marks::choice(ui, *when == option, text).clicked() {
                    *when = option;
                }
                menu::note(ui, option.note());
            }
        });
}

fn until_words(until: Until) -> (&'static str, &'static str) {
    match until {
        Until::Passes => (
            "Until it passes",
            "Tries again after a failure, up to a limit. Only the last try counts.",
        ),
        Until::Fails => (
            "Until it fails",
            "Runs over and over, up to a limit, to catch a failure that comes and goes.",
        ),
        Until::Count => (
            "Several times",
            "Runs that many times, and passes if it passed each time.",
        ),
    }
}

/// How often a step runs, at the end of its row.
pub(super) fn repeat(ui: &mut Ui, repeat: &mut Option<Repeat>, tag: &str) {
    let words = repeat.map_or(ONCE, |r| until_words(r.until).0);
    let r = dropdown(ui, RichText::new(words), true);
    let r = said::named(r, &format!("{words} for {tag}"));
    let chosen = Until::ALL
        .iter()
        .position(|until| repeat.is_some_and(|r| r.until == *until));
    menu::under(&r, &format!("How often {tag} runs"))
        .width(330.0)
        // Once comes first.
        .start(chosen.map_or(0, |n| n + 1))
        .show(|ui| {
            if marks::choice(ui, repeat.is_none(), ONCE).clicked() {
                *repeat = None;
            }
            for until in Until::ALL {
                let (words, note) = until_words(until);
                let chosen = repeat.is_some_and(|r| r.until == until);
                if marks::choice(ui, chosen, words).clicked() && !chosen {
                    // A change of rule keeps the limits already on screen.
                    repeat.get_or_insert_with(|| Repeat::new(until)).until = until;
                }
                menu::note(ui, note);
            }
        });
}

/// The limit of a step that repeats, and the wait between two times:
/// "Up to 5 tries, 10 seconds apart".
pub(super) fn limits(
    ui: &mut Ui,
    repeat: &mut Option<Repeat>,
    tag: &str,
    at: &Path,
    fields: &mut Limits,
) {
    let Some(r) = repeat else {
        fields.remove(at);
        return;
    };
    let [count_text, wait_text] = fields
        .entry(at.clone())
        .or_insert_with(|| [r.times.to_string(), r.wait_s.to_string()]);
    let (times, wait) = ui
        .horizontal_wrapped(|ui| {
            let (lead, unit) = match r.until {
                Until::Count => ("Runs", "times,"),
                _ => ("Up to", "tries,"),
            };
            widgets::small_muted(ui, lead);
            let times = number(
                ui,
                &mut r.times,
                MAX_TIMES,
                count_text,
                &format!("Times for {tag}"),
            );
            widgets::small_muted(ui, unit);
            let name = format!("Seconds apart for {tag}");
            let wait = number(ui, &mut r.wait_s, MAX_WAIT_S, wait_text, &name);
            widgets::small_muted(ui, "seconds apart");
            (times, wait)
        })
        .inner;
    if !(2..=MAX_TIMES).contains(&r.times) {
        let why = format!("Choose from 2 to {} times.", count(MAX_TIMES as usize));
        let error = widgets::error_text(ui, &why);
        said::error_of(ui, &times, &error);
    }
    if r.wait_s > MAX_WAIT_S {
        let why = format!(
            "Choose a wait of at most {} seconds.",
            count(MAX_WAIT_S as usize)
        );
        let error = widgets::error_text(ui, &why);
        said::error_of(ui, &wait, &error);
    }
}

/// Never turn a paste like "1.5" into 15 runs. Keep invalid text in
/// the field, with a value outside both allowed ranges until corrected.
fn number(ui: &mut Ui, n: &mut u32, most: u32, text: &mut String, name: &str) -> Response {
    let edit = TextEdit::singleline(text)
        .id_salt(name)
        .hint_text(if most == MAX_WAIT_S { "0" } else { "" })
        .desired_width(most.to_string().len() as f32 * 9.0);
    let r = widgets::field(ui, edit);
    super::command_fields::named(&r, name, text);
    if r.changed() {
        *n = match text.trim() {
            "" => 0,
            digits => digits.parse().unwrap_or(u32::MAX),
        };
    }
    r
}

/// A button, and the command of the project chosen in its menu for a step,
/// or to add as one. It says `words`, and `selected` is the one there is.
pub(super) fn pick(
    ui: &mut Ui,
    p: &Project,
    selected: Option<CommandId>,
    words: &str,
    tag: &str,
) -> (Response, Option<CommandId>) {
    let r = match selected {
        Some(_) => dropdown(ui, RichText::new(words), true),
        None => ui.button(words),
    };
    let r = said::named(r, &format!("{words} for {tag}"));
    let r = match selected.and_then(|id| crate::chain::member(p, id)) {
        Some(command) => r.tip(widgets::mono(&command.line)),
        None => r,
    };
    let mut picked = None;
    let commands = || p.commands.iter().filter(|c| eligible(c));
    let chosen = commands().position(|c| Some(c.id) == selected);
    menu::under(&r, &format!("Choose a command for {tag}"))
        .width(300.0)
        .start(chosen.unwrap_or_default())
        .show(|ui| {
            // Leave room on the side of the button the popup opens on.
            // The scrolling area also follows the keyboard to a late choice.
            let room = (ui.ctx().content_rect().height() * 0.4).min(360.0);
            let area = egui::ScrollArea::vertical().max_height(room);
            super::scroll::show(ui, area, |ui| {
                for c in commands() {
                    let chosen = Some(c.id) == selected;
                    let r = marks::choice(ui, chosen, &c.label).tip(widgets::mono(&c.line));
                    if r.clicked() {
                        picked = Some(c.id);
                    }
                }
            });
        });
    (r, picked)
}
