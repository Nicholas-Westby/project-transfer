//! The viewer's title, and its header over each copy: whose it is, its size
//! and age, and what the transfer does to it.

use super::side_marks::{self, Whose};
use super::theme::Palette;
use super::tips::Tips as _;
use super::transfer_running::fit;
use super::widgets::{self, ago};
use super::{dialogs, said};
use crate::model::Direction;
use crate::transfer::projects::now_ms;
use crate::units::size;
use crate::viewer::{Copies, FileView, Pane};
use egui::text::TextWrapping;
use egui::{Align, Color32, FontSelection, Label, RichText, Ui, WidgetText};
use std::sync::Arc;

/// A window lower than this has room for one line of a title.
const LOW: f32 = 340.0;

/// The viewer's title, `text`, in two lines at most: a long path would push
/// the buttons off a small window. Its middle goes, as its end is the file.
/// All of it shows on hover, and a screen reader says it.
pub(super) fn title(ui: &mut Ui, text: &str) {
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
    dialogs::titled(ui, &r);
    if cut {
        r.tip(text);
    }
}

/// Which computer's copy a pane shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Here,
    There,
}

/// One copy's name, size, age and what the transfer does to it.
pub(super) fn header(
    ui: &mut Ui,
    side: Side,
    pane: &Result<Pane, String>,
    view: &FileView,
    direction: Direction,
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
    let (role, color) = role(view.ask.copies, side, direction, unticked, &pal);
    ui.horizontal_wrapped(|ui| {
        side_marks::show(ui, whose);
        ui.label(RichText::new(name).strong().color(whose.color(&pal)));
        if let Ok(p) = pane {
            let when = ago(now_ms(), p.mtime_ms);
            widgets::small_muted(ui, format!("{}, modified {when}", size(p.size)));
        }
        ui.label(RichText::new(role).small().strong().color(color));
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
