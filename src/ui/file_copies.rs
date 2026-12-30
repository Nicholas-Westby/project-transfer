//! What the viewer shows of a file's copies: what is said of them and whose
//! each is (`about`), and their lines, which open at the first difference,
//! or the pictures they are.

use super::file_layout::Lines;
use super::file_notes::text_of;
use super::file_pair::Two;
use super::file_panes::{One, single};
use super::pictures::two::{self, Two as Pictures};
use super::pictures::{self, words};
use super::{file_both, file_diffs, widgets};
use crate::pictures::Picture;
use crate::viewer::text::Text;
use crate::viewer::{Alike, Body, FileView, Pane, Shown};
use egui::Ui;

mod about;

/// The copies the sheet shows, and what is said of them.
pub struct Copied<'a> {
    view: &'a FileView,
    shown: &'a Shown,
    peer: &'a str,
    /// The file's line is unticked.
    unticked: bool,
    /// Long lines go on in the next row.
    wrap: bool,
    /// The sentence on what differs, and whether it fits beside its
    /// buttons. If not, it goes over them with the rest of what is said.
    differs: Option<String>,
    beside: bool,
}

impl<'a> Copied<'a> {
    /// What `view` shows, if its copies were read. Long lines go on in the
    /// next row if they `wrap`.
    pub fn new(
        ui: &Ui,
        view: &'a FileView,
        peer: &'a str,
        unticked: bool,
        wrap: bool,
    ) -> Option<Copied<'a>> {
        let shown = view.shown.as_deref()?;
        let all = &shown.differences;
        let there = format!("on {peer}");
        let differs = file_diffs::summary(shown, &there, wrap);
        Some(Copied {
            view,
            shown,
            peer,
            unticked,
            wrap,
            beside: file_diffs::fits(ui, &differs, all.len()),
            differs: (!all.is_empty()).then_some(differs),
        })
    }

    fn all(&self) -> impl Iterator<Item = &'a Result<Pane, String>> {
        [&self.shown.here, &self.shown.there].into_iter().flatten()
    }

    /// Whether any lines show.
    pub fn has_lines(&self) -> bool {
        self.all().filter_map(text_of).any(|t| !t.is_empty())
    }

    /// Whether any pictures show.
    pub fn has_pictures(&self) -> bool {
        self.all().any(|pane| picture_of(pane).is_some())
    }

    /// The copy here and the other one, as far as they are pictures.
    fn each_picture(&self) -> [Option<&'a Picture>; 2] {
        [&self.shown.here, &self.shown.there].map(|pane| pane.as_ref().and_then(picture_of))
    }

    /// The copies, if both are pictures.
    fn pictures(&self) -> Option<[&'a Picture; 2]> {
        let [here, there] = self.each_picture();
        Some([here?, there?])
    }

    /// The copy that is a picture, `0` if it is the one here, where nothing
    /// shows of the other one.
    fn one_picture(&self) -> Option<(usize, &'a Picture)> {
        let both = self.shown.here.as_ref().zip(self.shown.there.as_ref());
        let (here, there) = both.filter(|_| !self.has_lines())?;
        match [picture_of(here), picture_of(there)] {
            [Some(picture), None] => Some((0, picture)),
            [None, Some(picture)] => Some((1, picture)),
            _ => None,
        }
    }

    /// Whether the copies are one and the same file, of which more may have
    /// been compared than shows.
    fn same(&self) -> bool {
        self.shown.alike == Some(Alike::Bytes)
    }

    /// The copies' lines, `tall` points of them, with the buttons that go
    /// from one difference to the next, or the pictures they are.
    pub fn copies(&self, ui: &mut Ui, tall: f32) {
        let rel = &self.view.ask.rel;
        let there = format!("on {}", self.peer);
        let names = [format!("{rel} here"), format!("{rel} {there}")];
        let one = |ui: &mut Ui, pane, i: usize| self.one(ui, pane, i, &names[i], (tall, 0.0));
        if let Some(pictures) = self.pictures() {
            let two = Pictures {
                pictures,
                compared: self.shown.compared.as_ref(),
                same: self.same(),
                names: [&names[0], &names[1]],
                whose: ["here", &there],
                opened: self.view.opened,
            };
            return two::show(ui, &two, tall);
        }
        if let Some((i, picture)) = self.one_picture() {
            let opened = self.view.opened;
            let other = [&self.shown.here, &self.shown.there][1 - i];
            let two = (i, picture);
            return two::one_of_two(ui, two, &names[i], (tall, opened), |ui| {
                let high = ui.max_rect().height();
                if let Some(pane) = other {
                    self.one(ui, pane, 1 - i, &names[1 - i], (high, high));
                }
            });
        }
        match (&self.shown.here, &self.shown.there) {
            (Some(here), Some(there)) => match text_of(here).zip(text_of(there)) {
                Some((a, b)) => self.both(ui, [a, b], &names, tall),
                None => ui.columns(2, |cols| {
                    // What stands in for one is as tall as the other.
                    let height = |p| pictures::height(&cols[0], p, tall);
                    let pictures = [here, there].into_iter().filter_map(picture_of);
                    let least = pictures.map(height).fold(0.0, f32::max);
                    for (i, pane) in [here, there].into_iter().enumerate() {
                        self.one(&mut cols[i], pane, i, &names[i], (tall, least));
                    }
                }),
            },
            (Some(here), None) if self.shown.waiting => match picture_of(here) {
                Some(p) => two::waiting(ui, p, &names[0], tall, self.view.opened),
                None => ui.columns(2, |cols| one(&mut cols[0], here, 0)),
            },
            (Some(here), None) => one(ui, here, 0),
            (None, Some(there)) => one(ui, there, 1),
            (None, None) => {}
        }
    }

    /// Both copies side by side, called `names`, in `tall` points with the
    /// buttons over them.
    fn both(&self, ui: &mut Ui, texts: [&Text; 2], names: &[String; 2], tall: f32) {
        let there = format!("on {}", self.peer);
        let two = Two {
            lines: Lines {
                texts,
                rows: &self.shown.rows,
                within: &self.shown.within,
                differences: &self.shown.differences,
            },
            names: [&names[0], &names[1]],
            in_order: false,
            whose: ["here", &there],
            opened: self.view.opened,
            wrap: self.wrap,
        };
        let differs = self.differs.as_deref().filter(|_| self.beside);
        file_both::show(ui, &two, differs, tall);
    }

    /// The lines or the picture of one copy, called `name`, in `tall` points,
    /// or what stands in for them, in `least` or more. The other computer's
    /// is the copy `1`.
    fn one(
        &self,
        ui: &mut Ui,
        pane: &Result<Pane, String>,
        copy: usize,
        name: &str,
        (tall, least): (f32, f32),
    ) {
        let pane = match pane {
            Ok(pane) => pane,
            Err(why) => {
                widgets::error_text(ui, why);
                return;
            }
        };
        let opened = self.view.opened;
        let text = match &pane.body {
            Body::Text(text) => text,
            Body::Picture(p) => return pictures::viewed(ui, p, name, tall, opened),
            Body::Unshown(what) => {
                let there = (copy == 1).then_some(self.peer);
                let why = words::unshown(what, pane.size, there);
                return pictures::none(ui, &why, least);
            }
        };
        if text.is_empty() {
            widgets::muted(ui, "This copy is empty.");
            return;
        }
        let one = One {
            text,
            name,
            opened,
            wrap: self.wrap,
        };
        single(ui, &one, tall);
    }
}

fn picture_of(pane: &Result<Pane, String>) -> Option<&Picture> {
    match pane {
        Ok(Pane {
            body: Body::Picture(picture),
            ..
        }) => Some(picture),
        _ => None,
    }
}

#[cfg(test)]
#[path = "file_copies_tests.rs"]
mod tests;
