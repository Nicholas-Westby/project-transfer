//! A line of a card on a project's page (`file_cards`): a file, or the
//! project's description, with a box to tick, what happened to it and what
//! shows it.

use super::card_parts::key;
use super::path_cut::path_cut;
use super::theme::Palette;
use super::{App, focus, links, page_viewer, rows, said, tick_mark, widgets};
use crate::model::Project;
use crate::transfer::changed::Edit;
use crate::transfer::check::Side;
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
/// that one in `color`, and the link `show`, if the line has one. `id` tells
/// the line from the others. Returns the box, and whether the link was
/// clicked.
fn row(
    ui: &mut Ui,
    id: impl Hash + Debug + Copy,
    on: &mut bool,
    text: impl FnOnce(&Ui, f32) -> RichText,
    (word, color): (&str, Color32),
    show: Option<(&str, &str)>,
) -> (Response, bool) {
    // The next check may find a file that goes above it.
    focus::keep(ui, id, |ui| {
        let ends = rows::Ends::new(ui, ("line", id)).truncate();
        let line = |ui: &mut Ui| {
            let mark = ui.spacing().icon_width + ui.spacing().icon_spacing;
            // What lights it up goes on past its words, and isn't cut.
            let lit = links::REACH + 2.0;
            let text = text(ui, ui.available_width() - mark - lit);
            tick_mark::checkbox(ui, on, text)
        };
        ends.show(ui, line, |ui| {
            ui.label(RichText::new(word).small().color(color));
            links::room(ui);
            link(ui, show)
        })
    })
}

/// The link `words` that shows the file `path`, or the room of one, so that
/// what is before it stands in a column.
pub(super) fn link(ui: &mut Ui, show: Option<(&str, &str)>) -> bool {
    let wide = |words: &str| widgets::text_width(ui, words);
    let widest = ["Diff", "View"].map(wide).into_iter().fold(0.0, f32::max);
    let Some((words, path)) = show else {
        ui.add_space(widest);
        return false;
    };
    ui.add_space(widest - wide(words));
    let route = Palette::of(ui.ctx()).route;
    let r = links::quiet(ui, words, Some(route));
    said::named(r, &format!("{words} {path}")).clicked()
}

impl App {
    /// A file of `p` that `by` changed, with a box to tick, what happened to
    /// it and a link that shows it. Returns whether that one was clicked.
    pub(super) fn line(&mut self, ui: &mut Ui, p: &Project, l: &Listed, by: Side) -> bool {
        let path = full(&self.view.cards.list, l);
        let word = word(ui, l.edit);
        let mut on = !self.view.cards.unticked.contains(&key(l));
        let cut = |ui: &Ui, room: f32| {
            let fits = |t: &str| widgets::text_width(ui, widgets::small_mono(t)) <= room;
            widgets::small_mono(path_cut(&path, fits))
        };
        let shows = page_viewer::shows(p, l, Some(by));
        let show = shows.then(|| (page_viewer::words(l, Some(by)), &path[..]));
        let id = ("file", l.folder, &l.rel);
        let (r, opened) = row(ui, id, &mut on, cut, word, show);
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
        opened
    }

    /// The project's description, where its card's computer edited it later.
    pub(super) fn description_line(&mut self, ui: &mut Ui) {
        const NAME: &str = "Project description";
        let word = word(ui, Edit::Changed);
        let mut on = !self.view.cards.no_description;
        let name = |_: &Ui, _: f32| RichText::new(NAME);
        let r = row(ui, "description", &mut on, name, word, None).0;
        said::checkbox(&r, on, &format!("{NAME}, {}", word.0));
        self.view.cards.no_description = !on;
    }
}
