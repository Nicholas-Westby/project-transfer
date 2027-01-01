//! The button that offers a tour: the guide's face and "Tour", the same
//! beside a heading in the window and at the foot of a sheet.

use super::{Frame, Topic, guide, store};
use crate::ui::{focus, links, said, theme::Palette, tips::Tips as _, widgets};
use crate::ui::{settings, tick_mark};
use egui::{Atom, Button, Id, IdSalt, RichText, Ui, vec2};

const FACE: f32 = 17.0;
const TALL: f32 = 26.0;
const GAP: f32 = 6.0;

/// Offers the tour of `topic`, unless its user has the tours hidden.
/// Pressed, it shows what the tour is: a second choice there starts the
/// clock and the voice.
pub(in crate::ui) fn offer(ui: &mut Ui, topic: Topic) {
    show(ui, topic, true);
}

/// `offer` in what is left of a row, such as beside a heading or at the left
/// end of a sheet's buttons: with little room it is the face alone, and with
/// none, as in a very narrow window, it isn't there.
pub(in crate::ui) fn offer_beside(ui: &mut Ui, topic: Topic) {
    let pad = 2.0 * ui.spacing().button_padding.x;
    let words = GAP + widgets::text_width(ui, RichText::new("Tour"));
    let room = ui.available_width() - FACE - pad;
    if room >= 0.0 {
        show(ui, topic, room >= words);
    }
}

/// The heading `text` in a row of its own, with the tour of `topic` beside
/// it. While the tours are hidden the row is no taller than the heading.
pub(in crate::ui) fn heading(ui: &mut Ui, text: &str, topic: Topic) {
    // One part either way, so that what follows keeps the keyboard.
    focus::keep(ui, ("heading", text), |ui| match super::frame(ui).hidden {
        true => drop(widgets::section(ui, text)),
        false => drop(ui.horizontal(|ui| heading_in_row(ui, text, topic))),
    });
}

/// `heading` in a row that goes on after it.
pub(in crate::ui) fn heading_in_row(ui: &mut Ui, text: &str, topic: Topic) {
    widgets::section(ui, text);
    links::room(ui);
    offer_beside(ui, topic);
}

fn show(ui: &mut Ui, topic: Topic, words: bool) {
    if super::frame(ui).hidden {
        return;
    }
    // Known by its tour, not its place, which goes by the room there is.
    let own = Id::unique(("tour button", topic.name()));
    focus::keep_as(ui, own, |ui| button(ui, topic, words));
}

fn button(ui: &mut Ui, topic: Topic, words: bool) {
    let id = IdSalt::new("guide");
    let face = Atom::custom(id, vec2(FACE, FACE));
    let button = match words {
        true => {
            let ink = Palette::of(ui.ctx()).muted();
            Button::new((face, RichText::new("Tour").color(ink)))
        }
        false => Button::new(face),
    };
    let button = button.gap(GAP).corner_radius(TALL / 2.0);
    let laid = button.min_size(vec2(0.0, TALL)).atom_ui(ui);
    if let Some(at) = laid.rect(id) {
        guide::face(ui.painter(), at.center() + vec2(0.0, 1.5), FACE);
    }
    let name = format!("Tour · {}", topic.name());
    let r = said::named(laid.response, &name).tip(topic.about().text);
    if r.clicked() {
        store(
            ui,
            Frame {
                asked: Some(topic),
                ..super::frame(ui)
            },
        );
    }
}

/// The part of Settings that hides the tours, for whoever knows the window.
pub(in crate::ui) fn setting(ui: &mut Ui, on: &mut bool) {
    settings::section(ui, "Tours");
    tick_mark::explained(
        ui,
        on,
        "Show tours",
        "Turning this off hides every Tour button and the list of tours in Help.",
    );
    let frame = super::frame(ui);
    if *on && !frame.hidden && ui.button("Watch Project Transfer highlights").clicked() {
        store(
            ui,
            Frame {
                highlights: true,
                ..frame
            },
        );
    }
}
