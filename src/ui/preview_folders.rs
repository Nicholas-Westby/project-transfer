//! The folders a preview compares, and which computer each copy is on. On
//! two Macs a project often has the same path, and an arrow between two
//! alike says nothing.

use super::preview_view::ticks;
use super::theme::Palette;
use super::{rows, widgets};
use crate::model::Direction;
use crate::plain;
use crate::transfer::Preview;
use egui::text::LayoutJob;
use egui::{Label, RichText, TextFormat, TextStyle, Ui};

/// Each folder by name, with where it comes from and where it goes, so
/// even "nothing to do" says which copies matched.
pub(super) fn folder_lines(ui: &mut Ui, p: &Preview, peer: &str) {
    let pal = Palette::of(ui.ctx());
    let (from, to) = match p.request.direction {
        Direction::Push => ("this computer", peer),
        Direction::Pull => (peer, "this computer"),
    };
    for f in &p.folders {
        let created = match f.dest_will_be_created {
            true => " (will be created)",
            false => "",
        };
        // One of them is as the other computer sent it.
        let [source, dest] = [&f.source_path, &f.dest_path].map(|p| plain::line(p));
        // Where it goes starts a line of its own, unless one holds it all.
        let line = |then: &str| {
            sentence(
                ui,
                &[
                    (&f.name, Look::Name),
                    (&format!(" from {from} "), Look::Words),
                    (&source, Look::Path),
                    (&format!("{then}to {to} "), Look::Words),
                    (&dest, Look::Path),
                    (created, Look::Words),
                ],
            )
        };
        let one = line(" ");
        let fits = widgets::text_width(ui, one.clone()) <= ui.available_width();
        let text = if fits { one } else { line("\n") };
        ui.add(Label::new(text).wrap());
    }
    for l in &p.left_out {
        rows::text(ui, |ui| {
            ui.label(RichText::new(&l.name).strong().color(pal.ink));
            ui.label(RichText::new("Left out.").color(pal.changed));
            ui.add(Label::new(ticks(&l.reason, pal.muted())).wrap());
        });
    }
}

#[derive(Clone, Copy)]
enum Look {
    Name,
    Words,
    Path,
}

fn sentence(ui: &Ui, parts: &[(&str, Look)]) -> LayoutJob {
    let pal = Palette::of(ui.ctx());
    let mut job = LayoutJob::default();
    for (text, look) in parts {
        let (style, color) = match look {
            Look::Name => (TextStyle::Body, pal.ink),
            Look::Words => (TextStyle::Body, pal.muted()),
            Look::Path => (TextStyle::Monospace, pal.muted()),
        };
        let mut format = TextFormat::simple(style.resolve(ui.style()), color);
        format.valign = egui::Align::Center;
        job.append(text, 0.0, format);
    }
    job
}
