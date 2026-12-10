//! Page Up, Page Down, Home and End in an area of controls (`scroll::show`),
//! which egui's `ScrollArea` leaves alone: they move the keyboard a view's
//! worth of controls on or back, or to the first or the last, and the area
//! follows it (`scroll_reveal`).

use super::scroll_reveal::inside;
use egui::{Id, Key, Modifiers, Ui};

/// This frame's keys, for the content `ui` of an area once it is drawn,
/// with the control in it that has the keyboard, `within`. One area inside
/// another takes them first.
pub(super) fn keys(ui: &Ui, within: Option<Id>) {
    let Some(at) = within else {
        return;
    };
    // A field, a text that scrolls and a preview's list use them themselves.
    let control = ui.ctx().viewport(|v| {
        let w = v.this_pass.widgets.get(at);
        w.is_some_and(|w| w.sense.senses_click())
    });
    if !control || ui.ctx().text_edit_focused() {
        return;
    }
    let keys = [Key::PageDown, Key::PageUp, Key::Home, Key::End];
    let Some(key) = keys
        .into_iter()
        .find(|k| ui.ctx().input_mut(|i| i.consume_key(Modifiers::NONE, *k)))
    else {
        return;
    };
    let stops = stops(ui, at);
    let Some(here) = stops.iter().position(|(id, _)| *id == at) else {
        return;
    };
    let page = ui.clip_rect().height();
    let top = stops[here].1;
    let to = match key {
        Key::Home => 0,
        Key::End => stops.len() - 1,
        Key::PageDown => {
            let within_page = stops.iter().rposition(|(_, t)| *t <= top + page);
            within_page.filter(|n| *n > here).unwrap_or(here + 1)
        }
        _ => {
            let within_page = stops.iter().position(|(_, t)| *t >= top - page);
            within_page
                .filter(|n| *n < here)
                .unwrap_or(here.saturating_sub(1))
        }
    };
    if let Some((id, _)) = stops.get(to)
        && *id != at
    {
        ui.memory_mut(|m| m.request_focus(*id));
        ui.ctx().request_repaint();
    }
}

/// The stops in the area that `ui` is the content of, in the order they
/// read, each with its top; on the layer of `at`.
fn stops(ui: &Ui, at: Id) -> Vec<(Id, f32)> {
    let widgets = ui.ctx().viewport(|v| {
        let all = &v.this_pass.widgets;
        let Some(layer) = all.get(at).map(|w| w.layer_id) else {
            return Vec::new();
        };
        let stop = |w: &&egui::WidgetRect| w.enabled && w.sense.is_focusable();
        let found = all.get_layer(layer).filter(stop);
        found.map(|w| (w.id, w.rect.top())).collect::<Vec<_>>()
    });
    widgets
        .into_iter()
        .filter(|(id, _)| inside(ui, *id))
        .collect()
}
