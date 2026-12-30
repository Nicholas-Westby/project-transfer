//! What is said over the copies of a file, and whose each of them is.

use super::super::file_header::{Side, header};
use super::super::file_notes::{alike_note, endings_note, note, text_of};
use super::super::pictures::{self, actual, words};
use super::super::theme::Palette;
use super::super::{file_both, said, steady};
use super::{Copied, picture_of};
use crate::pictures::{Picture, Verdict};
use crate::viewer::Pane;
use egui::{Label, RichText, Ui, UiBuilder};

impl<'a> Copied<'a> {
    /// What the transfer does to the file, what the copies differ in that
    /// their lines don't show, and whose each copy is.
    pub fn about(&self, ui: &mut Ui) {
        let (shown, peer) = (self.shown, self.peer);
        let note = note(&self.view.ask, peer, self.unticked);
        let endings = endings_note(shown, peer);
        let alike = alike_note(shown, self.view.ask.opener, endings.is_some());
        let muted = Palette::of(ui.ctx()).muted();
        let differs = self.differs.clone().filter(|_| !self.beside);
        let short = words::cut_short(self.each_picture(), &format!("on {peer}"));
        let smaller = self.smaller(ui);
        let waits = self.waits();
        // What holds for the one here most likely does for the other too.
        let pictures = self.pictures().or(waits.map(|here| [here, here]));
        // Two computers can make other stills of one and the same file.
        let found = shown.compared.as_ref();
        let apart = !self.same() || found.is_some_and(|c| c.verdict == Verdict::Differ);
        let stills = pictures.filter(|_| apart).and_then(words::stills);
        let lines = [note, endings, alike, differs, short, smaller, stills];
        let waits = waits.is_some();
        steady::part(ui, "what is said", (self.view.opened, waits), |ui| {
            for line in lines.into_iter().flatten() {
                ui.add(Label::new(RichText::new(line).color(muted)).wrap());
            }
        });
        ui.add_space(6.0);
        steady::part(ui, "whose they are", (self.view.opened, waits), |ui| {
            self.headers(ui);
        });
    }

    /// The picture here, while the other copy is still read.
    fn waits(&self) -> Option<&'a Picture> {
        let here = self.shown.here.as_ref().filter(|_| self.shown.waiting);
        here.and_then(picture_of)
    }

    /// Whose each copy is, over it.
    fn headers(&self, ui: &mut Ui) {
        let (shown, peer) = (self.shown, self.peer);
        match (&shown.here, &shown.there) {
            (Some(here), Some(there)) => {
                // Over their copies, beside which there may be a bar.
                let lines = text_of(here).zip(text_of(there));
                let beside = lines.map_or(0.0, |_| file_both::beside(ui, self.view.opened));
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - beside);
                    ui.columns(2, |cols| {
                        self.header(&mut cols[0], Side::Here, here);
                        self.header(&mut cols[1], Side::There, there);
                    });
                });
            }
            (Some(here), None) if shown.waiting => ui.columns(2, |cols| {
                self.header(&mut cols[0], Side::Here, here);
                // As tall as the header it stands for, which will most
                // likely say as much as the one here.
                let mut ghost = cols[1].new_child(UiBuilder::new().invisible());
                self.header(&mut ghost, Side::There, here);
                cols[1].set_min_height(ghost.min_rect().height());
                said::busy(&mut cols[1], format!("Reading the copy on {peer}…"));
            }),
            (Some(here), None) => self.header(ui, Side::Here, here),
            (None, Some(there)) => self.header(ui, Side::There, there),
            (None, None) => {}
        }
    }

    /// Said where pictures are to show at their own size and don't quite.
    fn smaller(&self, ui: &Ui) -> Option<String> {
        if !actual::on(ui) {
            return None;
        }
        let compared = self.shown.compared.as_ref();
        if let Some(two) = self.pictures() {
            let part = pictures::kept_of_two(ui, two).part;
            return words::smaller(None, compared, part, None);
        }
        let [here, there] = self.each_picture();
        let one = here.or(there)?;
        let part = pictures::kept(ui, one).part;
        words::smaller(Some(one), None, part, there.map(|_| self.peer))
    }

    fn header(&self, ui: &mut Ui, side: Side, pane: &Result<Pane, String>) {
        header(ui, side, pane, self.view, self.peer, self.unticked);
    }
}
