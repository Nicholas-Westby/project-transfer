//! Every scrolling area goes through here, so that the keyboard can use
//! what is in one. A control that takes the keyboard out of sight is
//! brought into view (`scroll_reveal`), and Page Up, Page Down, Home and
//! End move the keyboard through the controls (`scroll_pages`). Text with
//! more of it than shows is a stop itself, and then the arrows, Page Up,
//! Page Down, Space, Home and End scroll it. egui's `ScrollArea` does
//! none of this.

use super::scroll_bar::{self, Drawn};
use super::scroll_reveal::{reveal, through};
use super::theme::decor;
use super::{focus, focus::Ring, links};
use egui::accesskit::Action;
use egui::emath::GuiRounding as _;
use egui::scroll_area::ScrollAreaOutput;
use egui::style::ScrollAnimation;
use egui::{
    Event, EventFilter, Id, Key, Rangef, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder,
    Vec2, WidgetInfo, vec2,
};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;

pub use super::scroll_bar::{Area, in_margin};

/// How far an arrow key scrolls text: about a line.
pub const LINE: f32 = 20.0;

/// How far outside lines that run to their area's edges its ring goes, such
/// as the tinted ones of a file.
pub(super) const EDGE: f32 = 4.0;

/// Further than any text is long: Home and End.
pub(super) const ALL: f32 = 1.0e7;

/// A scroll that is asked for happens at once. egui's animation, even one
/// of no length, ends a frame after the content was last placed, and
/// asks for no frame to place it again.
pub(super) fn prompt(area: ScrollArea) -> ScrollArea {
    area.animated(false)
}

/// `area`, scrolling sideways too while what is in it came out wider
/// than it the frame before, as zoomed in or in a narrow window, where
/// what can't wrap would otherwise be out of reach. Not otherwise: a
/// sideways bar under content that fits but for a point says nothing.
fn sideways(ui: &Ui, key: Id, area: ScrollArea) -> ScrollArea {
    let wide: bool = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    area.hscroll(wide)
}

/// Notes whether the content of the area `key` was wider than the area.
fn note_width<R>(ui: &Ui, key: Id, drawn: &Drawn<R>) {
    let wide = drawn.out.content_size.x > drawn.room + 1.0;
    if ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) != wide {
        ui.data_mut(|d| d.insert_temp(key, wide));
        ui.ctx().request_repaint();
    }
}

/// Asks for another frame where egui moved an area after what is in it was
/// `placed`, with its top at that height: on to the end of an output as a
/// line comes in, or back when there is less of it. egui asks for none, so
/// the last line stayed out of sight until something else had the window
/// drawn again.
fn note_move<R>(ui: &Ui, placed: f32, out: &ScrollAreaOutput<R>) {
    let now = out.inner_rect.top() - out.state.unclamped_offset().y;
    // egui places it at a whole pixel, which zoomed far out is more than
    // a point: without room for that, every frame would ask for the next.
    let pixel = 1.0 / ui.ctx().pixels_per_point();
    if (now - placed).abs() > pixel.max(1.0) {
        ui.ctx().request_repaint();
    }
}

/// Shows `area`, whose content is controls to stop at.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn show<R>(
    ui: &mut Ui,
    area: impl Into<Area>,
    add: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let mut within = None;
    let key = ui.next_auto_id().with("wider than its area");
    let area = area.into().map(|area| sideways(ui, key, prompt(area)));
    let drawn = scroll_bar::draw(ui, area, |ui, area, inside| {
        area.show(ui, |ui| {
            inside.enter(ui);
            let r = add(ui);
            within = reveal(ui, None);
            super::scroll_pages::keys(ui, within);
            r
        })
    });
    note_width(ui, key, &drawn);
    through(ui, within, drawn.out.inner_rect);
    drawn.out
}

/// Shows `area`, whose content is text to read, called `name`: while
/// there is more of it than shows, it is a stop for the keyboard. `salt`
/// tells it from the other areas of the `Ui` it is in.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn text<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    name: &str,
    area: impl Into<Area>,
    add: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let stop = stop_id(ui, &salt);
    let mut within = None;
    let key = stop.with("wider than its area");
    let area = area.into();
    let area = area.map(|area| sideways(ui, key, prompt(area)).id_salt(salt));
    let mut placed = 0.0;
    let drawn = scroll_bar::draw(ui, area, |ui, area, inside| {
        area.show(ui, |ui| {
            inside.enter(ui);
            placed = ui.max_rect().top();
            let r = stop_at(ui, stop, name, LINE, add);
            within = reveal(ui, Some(stop));
            r
        })
    });
    note_width(ui, key, &drawn);
    let ring = round(ui, drawn.all);
    let out = drawn.out;
    note_move(ui, placed, &out);
    after(ui, stop, more(&out), ring);
    through(ui, within, out.inner_rect);
    out
}

/// Where the ring of a text in `all` goes: sideways past the box of a lit
/// link at the end of a line, and up and down no further than what is over
/// and under the text leaves free. egui places what scrolls at a whole
/// pixel, which can be a little to the side of `all`, and draws the ring at
/// one too: it has to be clear of the box after both.
fn round(ui: &Ui, all: Rect) -> Rect {
    let scale = ui.pixels_per_point();
    let lit = links::REACH + decor::past_box(ui.ctx());
    let beside = ((lit + 1.0 + focus::stroke(ui).width) * scale).ceil() / scale;
    let [left, right] = [all.left(), all.right()].map(|x| x.round_to_pixels(scale));
    let across = Rangef::new(left - beside, right + beside);
    Rect::from_x_y_ranges(across, all.y_range().expand(4.0))
}

/// `text` for `rows` rows, each `row` high, of which `add` draws the ones
/// in sight. An arrow scrolls by a row.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn text_rows<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    name: &str,
    area: ScrollArea,
    (row, rows): (f32, usize),
    add: impl FnOnce(&mut Ui, Range<usize>) -> R,
) -> ScrollAreaOutput<R> {
    let stop = stop_id(ui, &salt);
    let area = Area::from(prompt(area).id_salt(salt));
    let drawn = scroll_bar::draw(ui, area, |ui, area, inside| {
        area.show_rows(ui, row, rows, |ui, range| {
            inside.enter(ui);
            stop_at(ui, stop, name, row, |ui| {
                // As egui does for the rows' own `Ui`: a row keeps its ids
                // wherever the text is scrolled to.
                ui.skip_ahead_auto_ids(range.start);
                add(ui, range)
            })
        })
    });
    let out = drawn.out;
    after(ui, stop, more(&out), out.inner_rect.expand(EDGE));
    let within = ui.memory(|m| m.has_focus(stop)).then_some(stop);
    through(ui, within, out.inner_rect);
    out
}

pub(super) fn stop_id(ui: &Ui, salt: impl Hash + Debug) -> Id {
    ui.make_persistent_id(("text that scrolls", salt))
}

/// Draws text as one thing. While there is more of it than shows, that
/// is a stop called `name`, which the keys scroll, an arrow by `line`.
pub(super) fn stop_at<R>(
    ui: &mut Ui,
    stop: Id,
    name: &str,
    line: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let [across, down]: [bool; 2] = ui.data(|d| d.get_temp(stop)).unwrap_or_default();
    let more = across || down;
    let sense = match more {
        true => Sense::focusable_noninteractive(),
        false => Sense::hover(),
    };
    let (clip, given) = (ui.clip_rect(), ui.max_rect());
    // Its id stays the same from frame to frame, or the keyboard would
    // drop out of it.
    let scope = UiBuilder::new().scope_id(stop).sense(sense);
    let drawn = ui.scope_builder(scope, |ui| {
        let r = ui.response();
        if more && r.has_focus() {
            keys(ui, &r, across, line, clip.height());
        }
        add(ui)
    });
    if more {
        // egui clips an area only the ways it scrolls: across, a vertical
        // one shows as wide as it is, and one that is scrolled sideways as
        // far as its content goes.
        let wide = given.union(drawn.response.rect).x_range();
        let view = clip.intersect(Rect::from_x_y_ranges(wide, clip.y_range()));
        // egui makes a `Ui` a container with no name, as large as its
        // content: this is what shows of it.
        let named = || WidgetInfo::labeled(Role::ScrollView, true, name);
        drawn.response.with_new_rect(view).widget_info(named);
        // egui scrolls for a screen reader that asks it of a widget.
        ui.ctx().accesskit_node_builder(stop, |node| {
            node.add_action(Action::ScrollDown);
            node.add_action(Action::ScrollUp);
        });
    }
    drawn.inner
}

/// How much more there is in an area than shows, across and down.
fn more<R>(out: &ScrollAreaOutput<R>) -> Vec2 {
    out.content_size - out.inner_rect.size()
}

/// Once the text is laid out: notes whether there is `more` of it than
/// shows, across and down, and draws `ring` while it has the keyboard.
pub(super) fn after(ui: &Ui, stop: Id, more: Vec2, ring: Rect) {
    // A stop from the next pass on.
    ui.data_mut(|d| d.insert_temp(stop, [more.x > 0.5, more.y > 0.5]));
    focus::note_as(ui, stop, ring, Ring::Own);
    if ui.memory(|m| m.has_focus(stop)) {
        focus::around(ui, ring);
    }
}

/// Scrolls the text `r`, which has the keyboard and shows `view` points
/// of its height, by this frame's keys.
fn keys(ui: &Ui, r: &Response, across: bool, line: f32, view: f32) {
    hold_arrows(ui, r, across);
    let page = (view - line).max(line);
    let keys = pressed(ui).into_iter();
    let by = keys.fold(Vec2::ZERO, |by, key| by + moved(key, line, page));
    let by = vec2(if across { by.x } else { 0.0 }, by.y);
    if by != Vec2::ZERO {
        ui.scroll_with_delta_animation(by, ScrollAnimation::none());
    }
}

/// Scrolls the area `ui` is in to its end, as the End key does.
pub(super) fn to_end(ui: &Ui) {
    ui.scroll_with_delta_animation(vec2(0.0, -ALL), ScrollAnimation::none());
}

/// How far a key, with or without Shift, moves text with lines `line`
/// high and a page of `page`: up for a key that shows what is further
/// down.
fn moved((key, shift): (Key, bool), line: f32, page: f32) -> Vec2 {
    match (key, shift) {
        (Key::ArrowDown, false) => vec2(0.0, -line),
        (Key::ArrowUp, false) => vec2(0.0, line),
        (Key::ArrowRight, false) => vec2(-line, 0.0),
        (Key::ArrowLeft, false) => vec2(line, 0.0),
        (Key::PageDown, false) | (Key::Space, false) => vec2(0.0, -page),
        (Key::PageUp, false) | (Key::Space, true) => vec2(0.0, page),
        (Key::End, false) => vec2(0.0, -ALL),
        (Key::Home, false) => vec2(0.0, ALL),
        _ => Vec2::ZERO,
    }
}

/// The arrows scroll what has the keyboard, and don't move the keyboard
/// to another control: up and down, and sideways too where `across`.
fn hold_arrows(ui: &Ui, r: &Response, across: bool) {
    let arrows = EventFilter {
        vertical_arrows: true,
        horizontal_arrows: across,
        ..Default::default()
    };
    focus::hold(ui, r, arrows);
}

/// The keys pressed this frame, in order, each with whether Shift was
/// held; none with another key held.
fn pressed(ui: &Ui) -> Vec<(Key, bool)> {
    let plain = |e: &Event| match e {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if modifiers.is_none() || modifiers.shift_only() => Some((*key, modifiers.shift)),
        _ => None,
    };
    ui.input(|i| i.events.iter().filter_map(plain).collect())
}

#[cfg(test)]
#[path = "scroll_tests.rs"]
pub(super) mod tests;
