//! A line of a card on a project's page (`file_cards`): a file, or the
//! project's description, with a box to tick and what happened to it.

use super::card_parts::key;
use super::path_cut::path_cut;
use super::theme::Palette;
use super::{App, focus, rows, said, tick_mark, widgets};
use crate::transfer::changed::Edit;
use crate::transfer::listed::{Listed, Listing};
use egui::{Color32, Response, RichText, Ui};
use std::fmt::Debug;
use std::hash::Hash;

/// A file's path, after its folder's name where the project has several.
pub(super) fn full(list: &Listing, l: &Listed) -> String {
    let rel = crate::plain::line(&l.rel);
    match list.place(l.folder) {
        Some(place) => format!("{place}/{rel}"),
        None => rel.to_string(),
    }
}

/// What happened to it, at the right end of its line.
fn word(ui: &Ui, edit: Edit) -> (&'static str, Color32) {
    let pal = Palette::of(ui.ctx());
    match edit {
        Edit::Added => ("new", pal.added),
        Edit::Changed => ("changed", pal.changed),
        Edit::Removed => ("removed", pal.removed),
    }
}

/// A box named by `text`, which is told how wide it can be beside `word`,
/// that one in `color`. `id` tells the line from the others.
fn row(
    ui: &mut Ui,
    id: impl Hash + Debug + Copy,
    on: &mut bool,
    text: impl FnOnce(&Ui, f32) -> RichText,
    (word, color): (&str, Color32),
) -> Response {
    // The next check may find a file that goes above it.
    focus::keep(ui, id, |ui| {
        let ends = rows::Ends::new(ui, ("line", id)).truncate();
        let line = |ui: &mut Ui| {
            let mark = ui.spacing().icon_width + ui.spacing().icon_spacing;
            let text = text(ui, ui.available_width() - mark);
            tick_mark::checkbox(ui, on, text)
        };
        ends.show(ui, line, |ui| {
            ui.label(RichText::new(word).small().color(color))
        })
        .0
    })
}

impl App {
    /// A file with a box to tick, and what happened to it.
    pub(super) fn line(&mut self, ui: &mut Ui, list: &Listing, l: &Listed) {
        let path = full(list, l);
        let word = word(ui, l.edit);
        let mut on = !self.view.cards.unticked.contains(&key(l));
        let cut = |ui: &Ui, room: f32| {
            let fits = |t: &str| widgets::text_width(ui, widgets::small_mono(t)) <= room;
            widgets::small_mono(path_cut(&path, fits))
        };
        let r = row(ui, ("file", l.folder, &l.rel), &mut on, cut, word);
        if self.view.cards.next.take_if(|k| *k == key(l)).is_some() {
            r.request_focus();
        }
        said::checkbox(&r, on, &format!("{path}, {}", word.0));
        if r.changed() {
            match on {
                true => self.view.cards.unticked.remove(&key(l)),
                false => self.view.cards.unticked.insert(key(l)),
            };
        }
    }

    /// The project's description, where its card's computer edited it later.
    pub(super) fn description_line(&mut self, ui: &mut Ui) {
        const NAME: &str = "Project description";
        let word = word(ui, Edit::Changed);
        let mut on = !self.view.cards.no_description;
        let name = |_: &Ui, _: f32| RichText::new(NAME);
        let r = row(ui, "description", &mut on, name, word);
        said::checkbox(&r, on, &format!("{NAME}, {}", word.0));
        self.view.cards.no_description = !on;
    }
}
