//! A file that goes with a run, as every sheet that lists some shows it: a
//! small picture of it, its name, what it is, and a button that shows it in
//! place. The sheet that starts a run, the one that asks to allow one and
//! the history of a command all draw their files here.

mod in_place;
mod opened;
mod thumb;
mod words;

pub(super) use opened::Opened;

use super::proposal::text;
use super::theme::Palette;
use super::{focus, held, links, rows, said, tips, widgets};
use crate::pictures::still::By;
use crate::proposals::fold::Reader;
use crate::run_files::{Look, Preview, Previews};
use crate::viewer::media::Why;
use egui::{Align, Button, Rect, Sense, Ui, vec2};
use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

/// The least room for a name beside the buttons.
const LEAST_NAME: f32 = 110.0;

/// One file, as a sheet knows it.
pub(super) struct Card<'a> {
    /// Its name, in the words of whoever chose it.
    pub name: &'a str,
    /// The input it goes with. Two can have a file of one name, and a
    /// button says which it is for.
    pub of: &'a str,
    pub size: Option<u64>,
    /// Where it is, if that tells it from another of its name: "in shots".
    pub place: Option<&'a str>,
    /// All of its path, where this computer's user chose it.
    pub path: Option<&'a Path>,
    pub known: Known,
}

impl Card<'_> {
    /// What its buttons call it.
    pub fn which(&self) -> String {
        match self.place {
            Some(place) => format!("{} {place}", self.name),
            None => self.name.into(),
        }
    }
}

/// What a sheet knows of what is in a file.
#[derive(Clone)]
pub(super) enum Known {
    /// It is being read.
    Soon,
    Here(Arc<Preview>),
    /// No more than its name and size.
    Nothing,
}

impl Known {
    /// What is in file number `n`, which is at `path` and `from` this
    /// computer's user or another computer. It is read while its card is in
    /// sight. Call it right before `card`.
    pub fn of(
        ui: &Ui,
        previews: &Previews,
        (path, from): (&Path, By),
        n: usize,
        opened: &Opened,
    ) -> Known {
        let at = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), thumb::SIZE.y));
        // What shows in place stays, however far up its card is by now, and
        // it does because its user asked to see it.
        let read = if opened.files.contains(&n) {
            previews.of(ui.ctx(), path, By::User)
        } else if ui.is_rect_visible(at) {
            previews.of(ui.ctx(), path, from)
        } else {
            previews.out_of_sight(ui.ctx(), path)
        };
        read.map_or(Known::Soon, Known::Here)
    }
}

/// What there is to see of a file in place.
#[derive(Clone, Copy)]
enum Shows<'a> {
    /// Something, once it is read.
    Soon,
    Look(&'a Look),
    Nothing,
}

fn shows(known: &Known) -> Shows<'_> {
    let preview = match known {
        Known::Here(preview) => preview,
        Known::Soon => return Shows::Soon,
        Known::Nothing => return Shows::Nothing,
    };
    match &preview.look {
        Look::Text(e) if e.text.is_empty() => Shows::Nothing,
        Look::Text(_) | Look::Picture(_) => Shows::Look(&preview.look),
        // The click on its button is what the first of these waits for.
        Look::Nothing(what) if matches!(what.why, Why::Unasked | Why::Late) => Shows::Soon,
        Look::Nothing(_) | Look::Online | Look::Failed(_) => Shows::Nothing,
    }
}

/// Draws file number `n` of a sheet, which shows in place while it is
/// `opened`. Whatever comes and goes in it, or above it, its button keeps
/// the keyboard.
pub(super) fn card(ui: &mut Ui, n: usize, card: &Card, opened: &mut Opened) {
    draw(ui, n, card, opened, None::<fn(&mut Ui)>);
}

/// `card` with what else there is to do with the file, which `more` draws
/// after the button that shows it.
pub(super) fn card_with<R>(
    ui: &mut Ui,
    n: usize,
    card: &Card,
    opened: &mut Opened,
    more: impl FnOnce(&mut Ui) -> R,
) -> R {
    draw(ui, n, card, opened, Some(more)).expect("it was drawn")
}

fn draw<R>(
    ui: &mut Ui,
    n: usize,
    card: &Card,
    opened: &mut Opened,
    more: Option<impl FnOnce(&mut Ui) -> R>,
) -> Option<R> {
    focus::keep(ui, ("a file", card.of, n), |ui| {
        let top = ui.cursor().top();
        let shows = shows(&card.known);
        let any = !matches!(shows, Shows::Nothing);
        let open = any && opened.files.contains(&n);
        // A click on its picture does what the button does, which the
        // keyboard and a screen reader have.
        let clicked = Cell::new(false);
        let mut now = open;
        // One run of a history hides its files as another shows its own.
        let row = rows::Ends::new(ui, ("a file", ui.scope_id()));
        let row = row
            .wrap()
            .height(thumb::SIZE.y)
            .least(thumb::SIZE.x + LEAST_NAME);
        let (_, more) = row.show(
            ui,
            |ui| {
                clicked.set(thumb::show(ui, card, any));
                about(ui, card);
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = links::gap(ui);
                now = button(ui, card, any, open, clicked.get());
                // Also when that button goes, as there is nothing to show.
                more.map(|more| focus::keep(ui, "more", more))
            },
        );
        if now != open {
            opened.turn(n, now);
        }
        if now {
            ui.add_space(6.0);
            let whole = opened.whole.contains(&n);
            let within = ui.scope(|ui| in_place::show(ui, card, shows, whole));
            if within.inner {
                match whole {
                    true => _ = opened.whole.remove(&n),
                    false => _ = opened.whole.insert(n),
                }
            }
            let read = matches!(shows, Shows::Soon);
            if opened.comes(ui, n, !open, read) {
                // Its name and its buttons stay over it: all of it if there
                // is room, else those and what fits under them.
                let all = within.response.rect.with_min_y(top);
                ui.scroll_to_rect(all, None);
            }
        }
        more
    })
}

/// The button that shows the file, or hides it again: also when something
/// else was `clicked` for it. Whether the file shows now. There is none for
/// one with nothing to show, unless that turns out while the keyboard is on
/// it.
fn button(ui: &mut Ui, card: &Card, any: bool, open: bool, clicked: bool) -> bool {
    let label = if open { "Hide" } else { "View" };
    let name = format!("{label} {} for {}", card.which(), card.of);
    if !any {
        if ui.memory(|m| m.has_focus(ui.next_auto_id())) {
            let off = Button::new(label).frame(false);
            said::named(held::button(ui, false, off), &name);
        }
        return false;
    }
    let route = Palette::of(ui.ctx()).route;
    let b = said::named(links::quiet(ui, label, Some(route)), &name);
    said::expanded(&b, open);
    match said::expansion(ui.ctx(), b.id) {
        Some(asked) => asked,
        None => open ^ (clicked || b.clicked()),
    }
}

/// Its name, all of it: what it ends in says what it is, and another
/// computer may have chosen it. What it is under that.
fn about(ui: &mut Ui, card: &Card) {
    let room = vec2(ui.available_width(), ui.available_height());
    let names = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        text::words(ui, &text::folded(ui, card.name, Reader::Person));
        widgets::small_muted(ui, words::facts(card));
    };
    // In the middle beside the picture, by how tall it was before.
    let id = ui.scope_id().with("about");
    let before: Option<f32> = ui.data(|d| d.get_temp(id));
    let two = ui.text_style_height(&egui::TextStyle::Body)
        + ui.text_style_height(&egui::TextStyle::Small);
    let over = ((thumb::SIZE.y - before.unwrap_or(two)) / 2.0).max(0.0);
    let drawn = ui.allocate_ui_with_layout(room, egui::Layout::top_down(Align::Min), |ui| {
        ui.add_space(over.floor());
        let at = ui.scope(names).response.rect;
        if let Some(path) = card.path {
            // Of no node of its own: the buttons beside it say it.
            let r = ui.interact(at, id.with("path"), Sense::hover());
            tips::tip(r, path.display().to_string());
        }
        at.height()
    });
    let tall = drawn.inner;
    if before != Some(tall) {
        ui.data_mut(|d| d.insert_temp(id, tall));
        if ui.is_visible() && before.is_some() {
            rows::again(ui.ctx(), "what is said of a file got taller");
        }
    }
}

#[cfg(test)]
#[path = "file_preview/tests.rs"]
mod tests;
