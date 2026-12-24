//! Page Up, Page Down, Home and End in an area of controls (`scroll::show`),
//! which egui's `ScrollArea` leaves alone: they move the keyboard a view's
//! worth of controls on or back, or to the first or the last, and the area
//! follows it (`scroll_reveal`). Text between two controls can be longer
//! than the view, such as a script to look over: it scrolls by, and only
//! then does the keyboard go on.

use super::scroll::{ALL, LINE};
use super::scroll_reveal::inside;
use egui::style::ScrollAnimation;
use egui::{Id, Key, Modifiers, Popup, Rangef, Response, Ui, vec2};

const KEYS: [Key; 4] = [Key::PageDown, Key::PageUp, Key::Home, Key::End];

/// This frame's key of those, which nothing else then gets.
fn pressed(ui: &Ui) -> Option<Key> {
    let take = |k: &Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, *k));
    KEYS.into_iter().find(take)
}

fn heading_id(id: Id) -> Id {
    id.with("the page keys go on from here")
}

/// Has the page keys go on from `r` too, a heading that is a stop. They
/// leave other stops that take no click to use the keys themselves.
pub(super) fn from_heading(r: &Response) {
    r.ctx.data_mut(|d| d.insert_temp(heading_id(r.id), true));
}

/// This frame's keys for the content `ui` of a sheet's body, once it is
/// drawn, while the keyboard is on the sheet's title or its buttons: they
/// scroll the body. It may be all text, without a control to go to.
pub(super) fn from_outside(ui: &Ui) {
    let on_top = ui.memory(|m| m.top_modal_layer()) == Some(ui.layer_id());
    let within = ui.memory(|m| m.focused()).is_some_and(|f| inside(ui, f));
    if !on_top || within || ui.ctx().text_edit_focused() || Popup::is_any_open(ui.ctx()) {
        return;
    }
    let page = page(ui.clip_rect().height());
    match pressed(ui) {
        Some(Key::PageDown) => scroll(ui, -page),
        Some(Key::PageUp) => scroll(ui, page),
        Some(Key::Home) => scroll(ui, ALL),
        Some(_) => scroll(ui, -ALL),
        None => {}
    }
}

/// How far a page key scrolls what shows `view` points: a line of it stays.
fn page(view: f32) -> f32 {
    (view - LINE).max(LINE)
}

fn scroll(ui: &Ui, by: f32) {
    ui.scroll_with_delta_animation(vec2(0.0, by), ScrollAnimation::none());
    ui.ctx().request_repaint();
}

/// How far `key` scrolls, with the keyboard on the stop `here` of those
/// with their tops at `tops`, rather than move it: while there is more text
/// before the next one than a page, or past the first or the last one, and
/// while the stop itself is out of sight that way.
fn reads(key: Key, tops: &[f32], here: usize, view: Rangef, all: Rangef) -> Option<f32> {
    let (tall, top) = (view.span(), tops[here]);
    let by = page(tall);
    let next = tops.get(here + 1).copied();
    let before = here.checked_sub(1).map(|n| tops[n]);
    match key {
        Key::PageDown => {
            let far = next.is_none_or(|t| t > top + tall);
            let to = next.unwrap_or(all.max);
            (top > view.max || (to > view.max && far)).then_some(-by)
        }
        Key::PageUp => {
            let far = before.is_none_or(|t| t < top - tall);
            let to = before.unwrap_or(all.min);
            (top < view.min || (to < view.min && far)).then_some(by)
        }
        Key::Home => (before.is_none() && all.min < view.min).then_some(ALL),
        _ => (next.is_none() && all.max > view.max).then_some(-ALL),
    }
}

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
    let heading = || ui.data(|d| d.get_temp::<bool>(heading_id(at)).is_some());
    if !(control || heading()) || ui.ctx().text_edit_focused() {
        return;
    }
    let Some(key) = pressed(ui) else {
        return;
    };
    let stops = stops(ui, at);
    let Some(here) = stops.iter().position(|(id, _)| *id == at) else {
        return;
    };
    let tops: Vec<f32> = stops.iter().map(|(_, top)| *top).collect();
    let (view, all) = (ui.clip_rect().y_range(), ui.min_rect().y_range());
    if let Some(by) = reads(key, &tops, here, view, all) {
        scroll(ui, by);
        return;
    }
    let page = view.span();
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

#[cfg(test)]
#[path = "scroll_pages_tests.rs"]
mod tests;
