//! The viewer's header over each copy: whose it is, its size and age, and
//! what the transfer does to it.

use super::theme::Palette;
use super::widgets::{self, ago};
use crate::model::Direction;
use crate::transfer::projects::now_ms;
use crate::units::size;
use crate::viewer::{Copies, FileView, Pane};
use egui::{Color32, RichText, Ui};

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
    let (role, color) = role(view.ask.copies, side, direction, unticked, &pal);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).strong().color(pal.ink));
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
