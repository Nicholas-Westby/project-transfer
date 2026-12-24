//! The button that offers a tour: the guide's face and "Tour", the same
//! beside a heading in the window and at the foot of a sheet.

use super::{Frame, Topic, guide, store};
use crate::ui::{said, theme::Palette, tips::Tips as _, widgets};
use egui::{Atom, Button, IdSalt, RichText, Ui, vec2};

const FACE: f32 = 17.0;
const TALL: f32 = 26.0;
const GAP: f32 = 6.0;

/// Offers the tour of `topic`. Pressed, it shows what the tour is: a
/// second choice there starts the clock and the voice.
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

fn show(ui: &mut Ui, topic: Topic, words: bool) {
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
    let r = said::named(laid.response, &name).tip(topic.about());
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
