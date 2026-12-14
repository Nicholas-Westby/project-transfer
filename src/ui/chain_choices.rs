//! What is chosen for each step of a chain in its editor: the command, when
//! it runs and how often. Each choice reads as a sentence where it stands,
//! and the menu it opens says what each of the others would do.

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
    menu::under(&r, &format!("When {tag} runs"))
        .width(330.0)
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
    menu::under(&r, &format!("How often {tag} runs"))
        .width(330.0)
        .show(|ui| {
            if marks::choice(ui, repeat.is_none(), ONCE).clicked() {
                *repeat = None;
            }
            for until in Until::ALL {
                let (words, note) = until_words(until);
                let chosen = repeat.is_some_and(|r| r.until == until);
                if marks::choice(ui, chosen, words).clicked() && !chosen {
                    *repeat = Some(Repeat::new(until));
                }
                menu::note(ui, note);
            }
        });
}

/// The limit of a step that repeats, and the wait between two times:
/// "Up to 5 tries, 10 seconds apart".
pub(super) fn limits(ui: &mut Ui, r: &mut Repeat, tag: &str) {
    ui.horizontal_wrapped(|ui| {
        let (lead, unit) = match r.until {
            Until::Count => ("Runs", "times,"),
            _ => ("Up to", "tries,"),
        };
        widgets::small_muted(ui, lead);
        number(
            ui,
            &mut r.times,
            MAX_TIMES,
            "2",
            &format!("Times for {tag}"),
        );
        widgets::small_muted(ui, unit);
        let name = format!("Seconds apart for {tag}");
        number(ui, &mut r.wait_s, MAX_WAIT_S, "0", &name);
        widgets::small_muted(ui, "seconds apart");
    });
    let why = match (r.times, r.wait_s) {
        (2..=MAX_TIMES, 0..=MAX_WAIT_S) => return,
        (2..=MAX_TIMES, _) => format!(
            "Choose a wait of at most {} seconds.",
            count(MAX_WAIT_S as usize)
        ),
        _ => format!("Choose from 2 to {} times.", count(MAX_TIMES as usize)),
    };
    widgets::error_text(ui, &why);
}

/// A field for a number up to `most`. It is empty for 0, or the next digit
/// typed would end up beside a 0 nobody typed.
fn number(ui: &mut Ui, n: &mut u32, most: u32, zero: &str, name: &str) {
    let mut text = match *n {
        0 => String::new(),
        n => n.to_string(),
    };
    let digits = most.to_string().len();
    let edit = TextEdit::singleline(&mut text)
        .id_salt(name)
        .char_limit(digits)
        .hint_text(zero)
        .desired_width(digits as f32 * 9.0);
    let r = widgets::field(ui, edit);
    super::command_fields::named(&r, name, &text);
    if r.changed() {
        text.retain(|c| c.is_ascii_digit());
        *n = text.parse().unwrap_or(0);
    }
}

/// A command of the project to choose for a step, or to add as one: the
/// button says `words`, and is the one `selected` when there is one.
pub(super) fn pick(
    ui: &mut Ui,
    p: &Project,
    selected: Option<CommandId>,
    words: &str,
    tag: &str,
) -> Option<CommandId> {
    let r = match selected {
        Some(_) => dropdown(ui, RichText::new(words), true),
        None => ui.button(words),
    };
    let r = said::named(r, &format!("{words} for {tag}"));
    let mut picked = None;
    menu::under(&r, &format!("Choose a command for {tag}"))
        .width(300.0)
        .show(|ui| {
            for c in p.commands.iter().filter(|c| eligible(c)) {
                let chosen = Some(c.id) == selected;
                let r = marks::choice(ui, chosen, &c.label).tip(widgets::mono(&c.line));
                if r.clicked() {
                    picked = Some(c.id);
                }
            }
        });
    picked
}
