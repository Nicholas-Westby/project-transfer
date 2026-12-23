//! Every scrolling area goes through here, so that the keyboard can use
//! what is in one. A control that takes the keyboard out of sight is
//! brought into view (`scroll_reveal`), and Page Up, Page Down, Home and
//! End move the keyboard through the controls (`scroll_pages`). Text with
//! more of it than shows is a stop itself, and then the arrows, Page Up,
//! Page Down, Space, Home and End scroll it. egui's `ScrollArea` does
//! none of this.

use super::focus;
use super::scroll_reveal::{reveal, through};
use egui::accesskit::Action;
use egui::scroll_area::ScrollAreaOutput;
use egui::style::ScrollAnimation;
use egui::style::Widgets;
use egui::{
    Event, EventFilter, Id, Key, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2,
    WidgetInfo, vec2,
};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;

/// How far an arrow key scrolls text: about a line.
pub const LINE: f32 = 20.0;

/// Further than any text is long: Home and End.
const ALL: f32 = 1.0e7;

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
fn note_width<R>(ui: &Ui, key: Id, out: &ScrollAreaOutput<R>) {
    let wide = out.content_size.x > out.inner_rect.width() + 1.0;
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

/// Runs `show` with scroll bars whose handle stands out 3:1 from its
/// track: egui draws a handle in a control's fill, which barely differs
/// from the ground the track is. What is inside the area keeps the style
/// it had (`inside`).
pub(super) fn handles<R>(ui: &mut Ui, show: impl FnOnce(&mut Ui, &Widgets) -> R) -> R {
    let kept = ui.visuals().widgets.clone();
    let pal = super::theme::Palette::of(ui.ctx());
    let w = &mut ui.visuals_mut().widgets;
    w.inactive.bg_fill = pal.outline;
    w.hovered.bg_fill = super::theme::mix(pal.outline, pal.ink, 0.3);
    w.active.bg_fill = pal.route;
    let out = show(ui, &kept);
    ui.visuals_mut().widgets = kept;
    out
}

/// Gives what is inside a scrolling area the style it had outside.
pub(super) fn inside(ui: &mut Ui, kept: &Widgets) {
    ui.visuals_mut().widgets = kept.clone();
}

/// Shows `area`, whose content is controls to stop at.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn show<R>(
    ui: &mut Ui,
    area: ScrollArea,
    add: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let mut within = None;
    let key = ui.next_auto_id().with("wider than its area");
    let area = sideways(ui, key, prompt(area));
    let out = handles(ui, |ui, kept| {
        area.show(ui, |ui| {
            inside(ui, kept);
            let r = add(ui);
            within = reveal(ui, None);
            super::scroll_pages::keys(ui, within);
            r
        })
    });
    note_width(ui, key, &out);
    through(ui, within, out.inner_rect);
    out
}

/// Shows `area`, whose content is text to read, called `name`: while
/// there is more of it than shows, it is a stop for the keyboard. `salt`
/// tells it from the other areas of the `Ui` it is in.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn text<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    name: &str,
    area: ScrollArea,
    add: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let stop = stop_id(ui, &salt);
    let mut within = None;
    let key = stop.with("wider than its area");
    let area = sideways(ui, key, prompt(area)).id_salt(salt);
    let mut placed = 0.0;
    let out = handles(ui, |ui, kept| {
        area.show(ui, |ui| {
            inside(ui, kept);
            placed = ui.max_rect().top();
            let r = stop_at(ui, stop, name, LINE, add);
            within = reveal(ui, Some(stop));
            r
        })
    });
    note_width(ui, key, &out);
    note_move(ui, placed, &out);
    after(ui, stop, more(&out), out.inner_rect);
    through(ui, within, out.inner_rect);
    out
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
    let area = prompt(area).id_salt(salt);
    let out = handles(ui, |ui, kept| {
        area.show_rows(ui, row, rows, |ui, range| {
            inside(ui, kept);
            stop_at(ui, stop, name, row, |ui| {
                // As egui does for the rows' own `Ui`: a row keeps its ids
                // wherever the text is scrolled to.
                ui.skip_ahead_auto_ids(range.start);
                add(ui, range)
            })
        })
    });
    after(ui, stop, more(&out), out.inner_rect);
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
/// `shows`, across and down, and marks it while it has the keyboard.
pub(super) fn after(ui: &Ui, stop: Id, more: Vec2, shows: Rect) {
    // A stop from the next pass on.
    ui.data_mut(|d| d.insert_temp(stop, [more.x > 0.5, more.y > 0.5]));
    if ui.memory(|m| m.has_focus(stop)) {
        // Outside the text, which runs to the area's edges.
        let ring = ui.spacing().item_spacing.x.min(4.0);
        focus::around(ui, shows.expand(ring));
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
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, arrows));
    if r.gained_focus() {
        // egui holds them from the frame after the keyboard came: have
        // that frame now, before the next key.
        ui.ctx().request_repaint();
    }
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
