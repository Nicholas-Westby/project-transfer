//! The keyboard in the panel under a command's row. What it is on there can
//! go away, as the field for replies does once their input has ended or the
//! run is over. On nothing, the next Tab would start at the top of the
//! window. So it goes on to the words on how things are, where an Enter
//! that was meant for the program presses nothing.

use super::output_reveal::Panel;
use super::{View, focus, links};
use egui::{Id, Label, Rect, Response, RichText, Sense, Ui, vec2};

/// The control of an output panel that had the keyboard when the panel was
/// last drawn.
#[derive(Clone, Copy)]
pub(super) struct On {
    panel: Panel,
    control: Id,
}

/// Adds `words`, called `id`, that the keyboard can be handed on to: a stop
/// while it is on them, and otherwise none that Tab would come to.
pub(super) fn words(ui: &mut Ui, id: Id, words: RichText) -> Response {
    focus::keep_as(ui, id, |ui| {
        let on = ui.memory(|m| m.has_focus(ui.next_auto_id()));
        let sense = match on {
            true => Sense::focusable_noninteractive(),
            false => Sense::hover(),
        };
        let r = ui.add(Label::new(words).sense(sense));
        if on {
            let around = r.rect.expand2(vec2(links::REACH, 4.0));
            focus::note(ui, r.id, around);
            focus::ring(ui, &r, around);
        }
        r
    })
}

impl View {
    /// Once `panel` is drawn, `within` that part of the window: where the
    /// control that had the keyboard in it is gone, `to` gets it.
    pub(super) fn hand_on(&mut self, ui: &Ui, panel: Panel, within: Rect, to: Id) {
        let Some(control) = ui.memory(|m| m.focused()) else {
            return;
        };
        let at = { ui.ctx() }.viewport(|v| v.this_pass.widgets.get(control).map(|w| w.rect));
        let was = { self.output_keyboard }.filter(|w| w.panel == panel && w.control == control);
        match (at, was) {
            (Some(at), _) if within.contains_rect(at) => {
                self.output_keyboard = Some(On { panel, control });
            }
            (None, Some(_)) => {
                ui.memory_mut(|m| m.request_focus(to));
                ui.ctx().request_repaint();
            }
            _ => {}
        }
    }
}
