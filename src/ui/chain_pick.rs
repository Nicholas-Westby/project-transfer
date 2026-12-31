//! The button and the menu that choose what a step does. This project's
//! commands are there at once, as in any menu. A field finds one as it is
//! typed, and what other projects have and what the app does itself is one
//! step further.

use super::tips::Tips as _;
use super::{menu, said, widgets};
use crate::chain::{BuiltIn, Does, Found, With, member, runs_in, titled};
use crate::model::Project;
use egui::text::LayoutJob;
use egui::{Align, FontSelection, Response, RichText, Ui};
use row::Pick;

mod built_in;
mod find;
mod list;
mod row;

const WIDE: f32 = 320.0;

/// What there is to choose from for a step of a chain of `p`.
#[derive(Clone, Copy)]
pub(super) struct Choices<'a> {
    pub all: &'a [Project],
    pub p: &'a Project,
    /// The paired computers, by the names they have now.
    pub computers: &'a [With],
}

impl Choices<'_> {
    fn picked(&self, pick: Pick) -> Does {
        match pick {
            Pick::Command(which) => which.into(),
            Pick::BuiltIn(task, with) => {
                let with = self.computers.iter().find(|w| Some(w.id) == with);
                BuiltIn {
                    with: with.cloned(),
                    ..BuiltIn::alone(task)
                }
                .into()
            }
        }
    }
}

/// A button, and what was chosen in its menu for a step, or to add as one.
/// It says `words`, and `present` is what the step does now.
pub(super) fn pick(
    ui: &mut Ui,
    from: Choices,
    present: Option<&Does>,
    words: &str,
    tag: &str,
) -> (Response, Option<Does>) {
    let r = match present {
        Some(does) => step(ui, from, does, words),
        None => ui.button(words),
    };
    let r = said::named(r, &format!("{words} for {tag}"));
    let menu = menu::under(&r, &format!("Choose a command for {tag}")).width(WIDE);
    let picked = find::menu(ui, menu, (from, present.map(Pick::of)), tag);
    (r, picked.map(|pick| from.picked(pick)))
}

/// How wide the button of a step is that says all of `words`.
pub(super) fn wide(ui: &Ui, words: &str) -> f32 {
    widgets::text_width(ui, words) + around(ui)
}

/// The mark of a menu, and what goes round it and the words.
fn around(ui: &Ui) -> f32 {
    let spacing = ui.spacing();
    2.0 * spacing.button_padding.x + spacing.icon_spacing + 10.0
}

/// The button of a step that is there. What it does shows in its tip, and
/// so does what it has no room for.
fn step(ui: &mut Ui, from: Choices, does: &Does, words: &str) -> Response {
    let room = ui.available_width() - around(ui);
    let fits = |text: &str| widgets::text_width(ui, text) <= room;
    let whole = fits(words);
    let found = match does {
        Does::Command(which) => member(from.all, from.p, *which),
        Does::BuiltIn(b) => {
            let r = widgets::dropdown(ui, RichText::new(words), true);
            return match whole {
                true => r.tip(b.about()),
                false => r.tip(format!("{words}\n{}", b.about())),
            };
        }
    };
    let Some(found) = found else {
        let r = widgets::dropdown(ui, RichText::new(words), true);
        return if whole { r } else { r.tip(words) };
    };
    let shown = match found.from() {
        Some(from) if !whole => cut(&found.command.label, from, fits),
        _ => words.into(),
    };
    let tip = script_tip(ui, &found, (!whole).then_some(words));
    widgets::dropdown(ui, RichText::new(shown), true).tip(tip)
}

fn script_tip(ui: &Ui, found: &Found, words: Option<&str>) -> LayoutJob {
    let mut tip = LayoutJob::default();
    let mut add = |text: RichText| {
        text.append_to(&mut tip, ui.style(), FontSelection::Default, Align::Center);
    };
    if let Some(words) = words {
        add(RichText::new(format!("{words}\n")));
    }
    if let Some(folder) = runs_in(found.project).filter(|_| found.elsewhere) {
        add(RichText::new("Runs in "));
        add(widgets::mono(format!(
            "{}\n",
            widgets::display_path(folder)
        )));
    }
    add(widgets::mono(&found.command.line));
    tip
}

/// "Format every… · shared-to…": a command's name and its project's, each
/// cut to as many letters as have room. With the end alone cut off, a long
/// name would leave it open whose the command is.
fn cut(label: &str, from: &str, fits: impl Fn(&str) -> bool) -> String {
    let short = |text: &str, most: usize| match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_string(),
    };
    let both = |most: usize| titled(&short(label, most), Some(&short(from, most)));
    let (mut least, mut most) = (1, label.chars().count().max(from.chars().count()).max(1));
    while least < most {
        let middle = (least + most).div_ceil(2);
        match fits(&both(middle)) {
            true => least = middle,
            false => most = middle - 1,
        }
    }
    both(least)
}

#[cfg(test)]
mod tests {
    use super::cut;

    #[test]
    fn each_of_two_long_names_keeps_its_share_of_the_room() {
        let in_room = |label, from, most| cut(label, from, |s| s.chars().count() <= most);
        let (format, tools) = ("Format every source file", "shared-tools-and-scripts");
        assert_eq!(
            in_room(format, tools, 60),
            "Format every source file · shared-tools-and-scripts"
        );
        assert_eq!(in_room(format, tools, 25), "Format eve… · shared-too…");
        // What a short one leaves goes to the other.
        assert_eq!(in_room("Lint", tools, 25), "Lint · shared-tools-and-…");
        assert_eq!(in_room(format, "web", 25), "Format every sourc… · web");
        // Never nothing, and no letter in halves.
        assert_eq!(in_room("Überall", "ñandú", 1), "Ü… · ñ…");
    }
}
