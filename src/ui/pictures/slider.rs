//! Two pictures in the same place with a line between them: left of it is
//! the copy here, right of it the other one. The line goes where it is
//! dragged or where its user clicks, and by the keys of any slider.

use super::laid::Laid;
use super::two::Two;
use super::{draw, words};
use crate::ui::focus;
use crate::ui::side_marks::{self, Whose};
use crate::ui::theme::{self, Palette};
use egui::accesskit::{Action, ActionData};
use egui::{
    CursorIcon, EventFilter, Id, Key, Modifiers, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// What takes hold of the line, wide and high.
const HANDLE: Vec2 = vec2(26.0, 36.0);
/// How wide what holds the mark of a computer is, at the top of the line,
/// and how far it is from the line and from the top.
const MARK: f32 = 20.0;
const AWAY: f32 = 7.0;
/// How far an arrow key moves the line, and Page Up or Page Down, in
/// hundredths of the picture.
const STEP: f64 = 2.0;
const LEAP: f64 = 10.0;

/// Where its user moved the line in the opening it is of, in hundredths of
/// the picture from the left.
#[derive(Clone, Copy)]
struct Line {
    opened: u64,
    at: f64,
}

fn key() -> Id {
    Id::unique("where the line between two pictures is")
}

/// Has the line start anew, wherever its user moved it.
pub(super) fn forget(ui: &Ui) {
    ui.data_mut(|d| d.remove::<Line>(key()));
}

/// Draws `two` one over the other at `all`, with the line at `start` until
/// its user moves it. What is round them up to `room` moves it too, so that
/// either end is easy to reach.
pub(super) fn show(ui: &Ui, two: &Two<'_>, laid: &Laid, (room, all): (Rect, Rect), start: f64) {
    let last: Option<Line> = ui.data(|d| d.get_temp(key()));
    let last = last.filter(|l| l.opened == two.opened);
    let at = last.map_or(start, |l| l.at);
    let id = ui.scope_id().with("the line between two pictures");
    let r = ui.interact(room, id, Sense::click_and_drag());
    let r = r.on_hover_cursor(CursorIcon::ResizeHorizontal);
    let now = moved(ui, &r, all, at);
    if now != at {
        let line = Line {
            opened: two.opened,
            at: now,
        };
        ui.data_mut(|d| d.insert_temp(key(), line));
    }
    let x = all.left() + all.width() * (now / 100.0) as f32;
    let halves = [all.with_max_x(x), all.with_min_x(x)];
    for (i, half) in halves.into_iter().enumerate() {
        let clip = ui.clip_rect().intersect(half.expand2(vec2(1.0, 1.0)));
        let clip = match i {
            0 => clip.with_max_x(x),
            _ => clip.with_min_x(x),
        };
        let p = ui.painter().with_clip_rect(clip);
        draw(&p, two.pictures[i], laid.part(all, i), 0);
    }
    // At their own size, only a part of them can be in sight.
    let sight = all.intersect(ui.clip_rect());
    whose(ui, sight, x);
    line(ui, &r, pos2(x, sight.center().y), sight);
    said(ui, &r, two, now);
}

/// Where the line goes that is `at`, by what its user does with it.
fn moved(ui: &Ui, r: &Response, all: Rect, at: f64) -> f64 {
    if r.is_pointer_button_down_on() || r.clicked() {
        // The arrow keys go on from where it was let go of.
        r.request_focus();
        if let Some(to) = r.interact_pointer_pos() {
            let part = (to.x - all.left()) / all.width();
            return (f64::from(part) * 100.0).clamp(0.0, 100.0);
        }
    }
    let keys = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..EventFilter::default()
    };
    focus::hold(ui, r, keys);
    let mut to = at;
    if r.has_focus() {
        let pressed = |key| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key)) as f64;
        to += STEP * (pressed(Key::ArrowRight) + pressed(Key::ArrowUp));
        to -= STEP * (pressed(Key::ArrowLeft) + pressed(Key::ArrowDown));
        to += LEAP * pressed(Key::PageUp);
        to -= LEAP * pressed(Key::PageDown);
        if pressed(Key::Home) > 0.0 {
            to = 0.0;
        }
        if pressed(Key::End) > 0.0 {
            to = 100.0;
        }
    }
    let to = asked(ui, r.id, to);
    if to.is_nan() {
        at
    } else {
        to.clamp(0.0, 100.0)
    }
}

/// Where a screen reader has the line `id` go that would go `to`.
fn asked(ui: &Ui, id: Id, to: f64) -> f64 {
    ui.input(|i| {
        let steps = |action| i.num_accesskit_action_requests(id, action) as f64;
        let to = to + STEP * (steps(Action::Increment) - steps(Action::Decrement));
        let set = i.accesskit_action_requests(id, Action::SetValue);
        let set = set.filter_map(|request| match request.data {
            Some(ActionData::NumericValue(value)) => Some(value),
            _ => None,
        });
        set.last().unwrap_or(to)
    })
}

/// Marks each side of the line at `x` with the computer whose copy shows
/// there.
fn whose(ui: &Ui, sight: Rect, x: f32) {
    let pal = Palette::of(ui.ctx());
    for (whose, badge) in [Whose::Here, Whose::There].into_iter().zip(marks(sight, x)) {
        if let Some(badge) = badge {
            ui.painter().rect_filled(badge, 4.0, pal.surface);
            let mark = Rect::from_center_size(badge.center(), Vec2::splat(side_marks::SIZE));
            side_marks::draw(ui.painter(), mark, whose, whose.color(&pal));
        }
    }
}

/// Where the marks left and right of the line at `x` are, each where its
/// side is wide enough for it. The line can be out of `sight`, and then the
/// one side that shows has its mark where the line went.
fn marks(sight: Rect, x: f32) -> [Option<Rect>; 2] {
    // Over what takes hold of the line, or beside that in a low picture.
    let low = sight.height() < HANDLE.y + 2.0 * (AWAY + MARK + AWAY);
    let (top, away) = match low {
        true => (sight.center().y - MARK / 2.0, HANDLE.x / 2.0 + AWAY),
        false => (sight.top() + AWAY, AWAY),
    };
    let here = x.min(sight.right()) - away - MARK;
    let there = x.max(sight.left()) + away;
    [here, there].map(|left| {
        let mark = Rect::from_min_size(pos2(left, top), Vec2::splat(MARK));
        let fits = left - 2.0 >= sight.left() && mark.right() + 2.0 <= sight.right();
        fits.then_some(mark)
    })
}

/// The line through `at` from the top of `all` to its bottom, with what
/// takes hold of it.
fn line(ui: &Ui, r: &Response, at: Pos2, all: Rect) {
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    let p = ui.painter();
    // Light in dark or dark in light, over whatever the pictures show.
    for (wide, color) in [(4.0, pal.surface), (2.0, pal.ink)] {
        p.vline(at.x, all.y_range(), Stroke::new(wide, color));
    }
    let handle = Rect::from_center_size(at, HANDLE.min(vec2(HANDLE.x, all.height().max(24.0))));
    let fill = match (r.is_pointer_button_down_on(), r.hovered()) {
        (true, _) => pal.press,
        (_, true) => pal.hover,
        _ => pal.control,
    };
    p.rect_filled(handle, form.radius, fill);
    let edge = Stroke::new(form.outline.max(1.0), pal.outline);
    p.rect_stroke(handle, form.radius, edge, StrokeKind::Inside);
    for way in [-1.0, 1.0] {
        let tip = at + vec2(way * 8.0, 0.0);
        let back = at.x + way * 3.5;
        let points = vec![tip, pos2(back, at.y - 4.5), pos2(back, at.y + 4.5)];
        p.add(Shape::convex_polygon(points, pal.ink, Stroke::NONE));
    }
    focus::note(ui, r.id, handle);
    focus::ring(ui, r, handle);
}

/// What a screen reader hears of the line that is `at`.
fn said(ui: &Ui, r: &Response, two: &Two<'_>, at: f64) {
    let name = format!(
        "Line between the copy {} and the one {}",
        two.whose[0], two.whose[1]
    );
    r.widget_info(|| WidgetInfo::slider(true, at, &name));
    let part = at.round();
    let value = match part as i32 {
        0 => format!("All of the copy {}", two.whose[1]),
        100 => format!("All of the copy {}", two.whose[0]),
        _ => format!(
            "{part}% of the copy {}, then the one {}",
            two.whose[0], two.whose[1]
        ),
    };
    let [here, there] = two.pictures.map(words::is);
    let more = format!("{here}, over {there}");
    ui.ctx().accesskit_node_builder(r.id, |n| {
        n.set_min_numeric_value(0.0);
        n.set_max_numeric_value(100.0);
        n.set_numeric_value_step(STEP);
        n.set_value(value);
        n.set_description(more);
        n.add_action(Action::SetValue);
        n.add_action(Action::Increment);
        n.add_action(Action::Decrement);
    });
}

#[cfg(test)]
#[path = "slider_tests.rs"]
mod tests;
