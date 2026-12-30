//! The button and the menu that choose the command of a step. This
//! project's commands are there at once, as in any menu. Where there are
//! many, or other projects have some too, a field finds one as it is
//! typed, and what other projects have is one step further, by project.

use super::tips::Tips as _;
use super::{marks, menu, said, widgets};
use crate::chain::{CommandRef, Found, eligible, member, runs_in, titled};
use crate::model::Project;
use egui::text::LayoutJob;
use egui::{Align, FontSelection, Response, RichText, Ui};

mod find;
mod list;

const WIDE: f32 = 320.0;
/// As many commands as a menu shows at once need no field to find one.
const FEW: usize = 12;

/// The projects and the chain's own, and the command that the step has.
type Of<'a> = ((&'a [Project], &'a Project), Option<CommandRef>);

/// A button, and the command chosen in its menu for a step of a chain of
/// `p`, or to add as one. It says `words`, and `present` is the one there
/// is.
pub(super) fn pick(
    ui: &mut Ui,
    (all, p): (&[Project], &Project),
    present: Option<CommandRef>,
    words: &str,
    tag: &str,
) -> (Response, Option<CommandRef>) {
    let found = present.and_then(|which| member(all, p, which));
    let r = match present {
        Some(_) => step(ui, found, words),
        None => ui.button(words),
    };
    let r = said::named(r, &format!("{words} for {tag}"));
    let menu = menu::under(&r, &format!("Choose a command for {tag}")).width(WIDE);
    let own = p.commands.iter().filter(|c| eligible(c)).count();
    let picked = match own > FEW || list::others(all, p).next().is_some() {
        true => find::menu(ui, menu, ((all, p), present), tag),
        false => plain(menu, p, present),
    };
    (r, picked)
}

/// The button of a step that is there. What it runs shows in its tip, and
/// so does what it has no room for.
fn step(ui: &mut Ui, found: Option<Found>, words: &str) -> Response {
    let spacing = ui.spacing();
    // The mark of a menu, and what goes round both.
    let around = 2.0 * spacing.button_padding.x + spacing.icon_spacing + 10.0;
    let room = ui.available_width() - around;
    let fits = |text: &str| widgets::text_width(ui, text) <= room;
    let whole = fits(words);
    let Some(found) = found else {
        let r = widgets::dropdown(ui, RichText::new(words), true);
        return if whole { r } else { r.tip(words) };
    };
    let shown = match found.from() {
        Some(from) if !whole => cut(&found.command.label, from, fits),
        _ => words.into(),
    };
    let mut tip = LayoutJob::default();
    let mut add = |text: RichText| {
        text.append_to(&mut tip, ui.style(), FontSelection::Default, Align::Center);
    };
    if !whole {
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
    widgets::dropdown(ui, RichText::new(shown), true).tip(tip)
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

/// The commands of `p` alone.
fn plain(menu: menu::Menu, p: &Project, present: Option<CommandRef>) -> Option<CommandRef> {
    let commands = || p.commands.iter().filter(|c| eligible(c));
    let chosen = commands().position(|c| Some(c.id.into()) == present);
    let mut picked = None;
    menu.start(chosen.unwrap_or_default()).show(|ui| {
        // Leave room on the side of the button the menu opens on.
        let room = (ui.ctx().content_rect().height() * 0.4).min(360.0);
        menu::list(ui, room, |ui| {
            for c in commands() {
                let chosen = Some(c.id.into()) == present;
                let r = marks::choice(ui, chosen, &c.label).tip(widgets::mono(&c.line));
                if r.clicked() {
                    picked = Some(c.id.into());
                }
            }
        });
    });
    picked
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
