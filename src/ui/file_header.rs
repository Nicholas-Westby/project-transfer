//! The viewer's title, and its header over each copy: whose it is, its size
//! and age, and what the transfer does to it, or whether it is the one that
//! was changed.

use super::file_steps::{Steps, has_words};
use super::side_marks::{self, Whose};
use super::theme::Palette;
use super::tips::Tips as _;
use super::transfer_running::fit;
use super::widgets::{self, ago};
use super::{dialogs, rows, said};
use crate::model::Direction;
use crate::transfer::check;
use crate::transfer::projects::now_ms;
use crate::units::size;
use crate::viewer::media::Unshown;
use crate::viewer::{Body, Copies, FileAsk, FileView, Opener, Pane};
use egui::text::TextWrapping;
use egui::{Align, Color32, FontSelection, Label, Response, RichText, Ui, WidgetText};
use std::sync::Arc;

/// A window lower than this has room for one line of a title.
const LOW: f32 = 340.0;

/// The viewer's title, `text`, with what goes to the files beside it.
/// Returns the one asked for.
pub(super) fn title<'a>(ui: &mut Ui, text: &str, steps: &'a Steps) -> Option<&'a FileAsk> {
    if !steps.any() {
        let r = name(ui, text);
        dialogs::titled(ui, &r);
        return None;
    }
    let words = has_words(ui);
    title_beside(ui, text, |ui| steps.show(ui, words))
}

/// The title `text` of a sheet with two copies, and `add` at its right end.
pub(super) fn title_beside<R>(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let row = rows::Ends::new(ui, "beside the title").spacing(16.0);
    let (r, added) = row.show(ui, |ui| name(ui, text), add);
    dialogs::titled(ui, &r);
    added
}

/// The title's words, in two lines at most: a long path would push the
/// buttons off a small window. Its middle goes, as its end is the file. All
/// of it shows on hover, and a screen reader says it.
fn name(ui: &mut Ui, text: &str) -> Response {
    let max_width = ui.available_width();
    let low = ui.ctx().content_rect().height() < LOW;
    let galley = fit(text, |text| {
        let text = WidgetText::from(RichText::new(text).heading());
        let job = text.into_layout_job(ui.style(), FontSelection::Default, Align::Min);
        let mut job = Arc::unwrap_or_clone(job);
        job.wrap = TextWrapping {
            max_width,
            max_rows: if low { 1 } else { 2 },
            ..Default::default()
        };
        ui.ctx().fonts_mut(|f| f.layout_job(job))
    });
    let cut = galley.text() != text;
    let r = ui.add(Label::new(galley));
    said::heading(ui, &r, text, 1);
    match cut {
        true => r.tip(text),
        false => r,
    }
}

/// Which computer's copy a pane shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Here,
    There,
}

/// One copy's name, size and age, and what the transfer does to it or
/// whether it is the one that was changed.
pub(super) fn header(
    ui: &mut Ui,
    side: Side,
    pane: &Result<Pane, String>,
    view: &FileView,
    peer: &str,
    unticked: bool,
) {
    let pal = Palette::of(ui.ctx());
    let name = match side {
        Side::Here => "Here".to_string(),
        Side::There => format!("On {peer}"),
    };
    let whose = match side {
        Side::Here => Whose::Here,
        Side::There => Whose::There,
    };
    let role = match view.ask.opener {
        Opener::Preview(way) => Some(role(view.ask.copies, side, way, unticked, &pal)),
        Opener::Page(by) => edited(view.ask.copies, side, by, &pal),
    };
    ui.horizontal_wrapped(|ui| {
        side_marks::show(ui, whose);
        ui.label(RichText::new(name).strong().color(whose.color(&pal)));
        if let Ok(p) = pane {
            let when = ago(now_ms(), p.mtime_ms);
            let what = match &p.body {
                // Its two sides stay on one line.
                Body::Picture(p) => format!("{}, ", p.facts().replace(' ', "\u{a0}")),
                Body::Unshown(Unshown { kind: Some(k), .. }) => format!("{}, ", k.name),
                Body::Text(_) | Body::Unshown(_) => String::new(),
            };
            widgets::small_muted(ui, format!("{what}{}, modified {when}", size(p.size)));
        }
        if let Some((role, color)) = role {
            ui.label(RichText::new(role).small().strong().color(color));
        }
    });
    if let Ok(p) = pane
        && p.cut
    {
        let first = size(p.shown);
        widgets::small_muted(
            ui,
            format!("Showing the first {first} of {}.", size(p.size)),
        );
    }
}

/// What `by`, or both computers, did to the copy on `side` since the last
/// transfer. Nothing for the copy of a file that was removed on the other
/// one.
fn edited(
    copies: Copies,
    side: Side,
    by: Option<check::Side>,
    pal: &Palette,
) -> Option<(&'static str, Color32)> {
    let its = by.is_none_or(|by| match by {
        check::Side::Here => side == Side::Here,
        check::Side::There => side == Side::There,
    });
    its.then_some(match copies {
        Copies::Here | Copies::There => ("New", pal.added),
        Copies::Both | Copies::SameContent => ("Changed", pal.changed),
    })
}

/// What the transfer does to the copy on `side`; nothing when the file is
/// `unticked`.
fn role(
    copies: Copies,
    side: Side,
    direction: Direction,
    unticked: bool,
    pal: &Palette,
) -> (&'static str, Color32) {
    let source = matches!(
        (side, direction),
        (Side::Here, Direction::Push) | (Side::There, Direction::Pull)
    );
    match copies {
        Copies::SameContent => ("Same content", pal.muted()),
        _ if unticked && source => ("Not sent", pal.muted()),
        _ if unticked => ("Stays as it is", pal.muted()),
        _ if source => ("Sent", pal.route),
        Copies::Both => ("Replaced", pal.changed),
        Copies::Here | Copies::There => ("Removed", pal.removed),
    }
}
