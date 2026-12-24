//! Brings the control the keyboard comes to into view in the scrolling
//! areas it is in (`scroll`), with the text around it. egui leaves it
//! where it is, in sight or not.

use egui::style::ScrollAnimation;
use egui::{Id, Rangef, Rect, Ui, WidgetRect};

/// How many passes bring a control into view. Of two areas, one inside
/// the other, the outer one only sees where the control ends up once the
/// inner one has moved.
const PASSES: u8 = 2;

/// Room left round a control brought into view.
pub(super) const ROOM: f32 = 8.0;

/// What shows of the control with the keyboard through the area it is
/// in, for the areas around that one.
#[derive(Clone, Copy)]
struct Through {
    id: Id,
    shows: Rect,
    pass: u64,
}

fn through_id() -> Id {
    Id::unique("what shows through a scrolling area")
}

/// Notes that the control `within` an area shows through no more than
/// `shows`, the part of the area on screen.
pub(super) fn through(ui: &Ui, within: Option<Id>, shows: Rect) {
    let Some(id) = within else {
        return;
    };
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| {
        let shows = match d.get_temp::<Through>(through_id()) {
            Some(t) if t.id == id && t.pass == pass => t.shows.intersect(shows),
            _ => shows,
        };
        d.insert_temp(through_id(), Through { id, shows, pass });
    });
}

/// What comes into view along with a control.
#[derive(Clone, Copy)]
struct Along {
    id: Id,
    down: Rangef,
    pass: u64,
}

fn along_id() -> Id {
    Id::unique("what comes into view along with a control")
}

/// Notes that what is at `down` comes into view with `control`, such as the
/// item it is the heading of: all of it, or as much as fits from its top.
pub(super) fn along(ui: &Ui, control: Id, down: Rangef) {
    let pass = ui.ctx().cumulative_pass_nr();
    let id = control;
    ui.data_mut(|d| d.insert_temp(along_id(), Along { id, down, pass }));
}

fn again_id() -> Id {
    Id::unique("what comes into view once more")
}

/// Has `control` come into view this pass as if the keyboard just came to
/// it: it had that already, and what is round it changed, as when the item
/// it is the heading of opens and a longer one over it folds.
pub(super) fn again(ui: &Ui, control: Id) {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(again_id(), (control, pass)));
}

/// Brings the control the keyboard just came to into view, if it is in
/// the area that `ui` is the content of, and says which it is. `own` is
/// that area as a stop itself, which is in view as it is.
pub(super) fn reveal(ui: &Ui, own: Option<Id>) -> Option<Id> {
    let within = ui.memory(|m| m.focused()).filter(|f| inside(ui, *f));
    let key = ui.unique_id().with("brought into view");
    let seen: Option<(Id, u8)> = ui.data(|d| d.get_temp(key));
    let Some(control) = within else {
        // The next control the keyboard comes to here is new again.
        if seen.is_some() {
            ui.data_mut(|d| d.remove::<(Id, u8)>(key));
        }
        return None;
    };
    let asked = Some((control, ui.ctx().cumulative_pass_nr()));
    let again = ui.data(|d| d.get_temp::<(Id, u64)>(again_id())) == asked;
    let left = match seen {
        Some((id, left)) if id == control && !again => left,
        _ => PASSES,
    };
    if left == 0 {
        return within;
    }
    // A click gave it the keyboard: it is under the pointer, in sight, and
    // moving it now would take it from under the click.
    let clicked = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    let left = match clicked || own == Some(control) {
        true => 0,
        false => left - 1,
    };
    ui.data_mut(|d| d.insert_temp(key, (control, left)));
    if clicked || own == Some(control) {
        return within;
    }
    if let Some(rect) = place(ui, control) {
        ui.scroll_to_rect_animation(rect, None, ScrollAnimation::none());
    }
    if left > 0 {
        ui.ctx().request_repaint();
    }
    within
}

/// What to bring into view for `control` in the area that `ui` is the
/// content of. One taller than the area can't show whole, and sees to the
/// part of it the keyboard is on: only when next to none of it shows, its
/// top, where that part starts.
fn place(ui: &Ui, control: Id) -> Option<Rect> {
    let r = ui.ctx().read_response(control)?;
    let now = ui.ctx().cumulative_pass_nr();
    let inner: Option<Through> = ui.data(|d| d.get_temp(through_id()));
    let rect = match inner {
        // In an area inside this one, what that one shows of it counts,
        // and all that one shows while it is still bringing it into view.
        Some(t) if t.id == control && t.pass == now => match r.rect.intersects(t.shows) {
            true => r.rect.intersect(t.shows),
            false => t.shows,
        },
        _ => r.rect,
    };
    let view = ui.clip_rect().height();
    if rect.height() > view {
        let shows = r.interact_rect.height();
        if shows >= 2.0 * super::scroll::LINE {
            return None;
        }
        let top = rect.top() - ROOM;
        return Some(Rect::from_x_y_ranges(
            across(ui, rect),
            Rangef::new(top, top + view),
        ));
    }
    let all = ui.min_rect().y_range();
    // egui keeps the spacing clear at the edge it scrolls to, which a
    // stretch as tall as the view would lose at the other edge.
    let room = view - 2.0 * ui.spacing().item_spacing.y;
    let along: Option<Along> = ui.data(|d| d.get_temp(along_id()));
    let along = along.filter(|a| a.id == control && a.pass == now);
    let y = match (along, neighbours(ui, control)) {
        (Some(a), _) => Rangef::new(a.down.min, a.down.max.min(a.down.min + room)),
        (None, Some((before, after))) => stretch(room, rect.y_range(), before, after, all),
        (None, None) => rect.y_range().expand(ROOM),
    };
    // Never past the content's ends: the area can't scroll there, and
    // egui would go on asking for frames to try.
    let y = Rangef::new(y.min.max(all.min), y.max.min(all.max));
    Some(Rect::from_x_y_ranges(across(ui, rect), y))
}

/// Where to scroll to sideways for a control at `rect`: nowhere while it
/// shows across, so the content doesn't shift under the keyboard; else as
/// much of it as fits, from its left.
fn across(ui: &Ui, rect: Rect) -> Rangef {
    let view = ui.clip_rect().x_range();
    if rect.left() >= view.min - 0.5 && rect.right() <= view.max + 0.5 {
        return view;
    }
    Rangef::new(rect.left(), rect.right().min(rect.left() + view.span()))
}

/// What to bring into view with a control at `at`, in an area `view` high
/// whose content spans `all`: the control with room round it, and as much
/// as fits of the text between it and the stops `before` and `after` it,
/// what is under it first. A control is often explained under it, and
/// text past the last control can be read in no other way.
pub(super) fn stretch(
    view: f32,
    at: Rangef,
    before: Option<f32>,
    after: Option<f32>,
    all: Rangef,
) -> Rangef {
    let (top, bottom) = (at.min - ROOM, at.max + ROOM);
    let bottom = after.unwrap_or(all.max).min(top + view).max(bottom);
    let top = before.unwrap_or(all.min).max(bottom - view).min(top);
    Rangef::new(top, bottom)
}

/// Whether the widget `id` is in the `Ui` called `area` or in one inside
/// it, going by what `get` knows of widgets. Where a widget is drawn
/// doesn't tell: an area's content reaches, unseen, over what is under
/// the area.
fn under<'a>(get: impl Fn(Id) -> Option<&'a WidgetRect>, area: Id, id: Id) -> bool {
    let mut at = id;
    // Deeper than a `Ui` is ever nested, and an end to two that name each
    // other.
    for _ in 0..64 {
        match get(at) {
            Some(w) if w.parent_id == area => return true,
            Some(w) if w.parent_id != at => at = w.parent_id,
            _ => return false,
        }
    }
    false
}

/// Whether the widget `id` is in the area that `ui` is the content of.
pub(super) fn inside(ui: &Ui, id: Id) -> bool {
    let area = ui.unique_id();
    ui.ctx().viewport(|v| {
        let get = |id| {
            let now = v.this_pass.widgets.get(id);
            now.or_else(|| v.prev_pass.widgets.get(id))
        };
        under(get, area, id)
    })
}

/// Where the stop made before `control` ends and the one made after it
/// starts, of the stops in the area that `ui` is the content of. Nothing
/// for a control inside another stop, such as a line of a list or a
/// button in text that scrolls: that stop shows what is around it.
fn neighbours(ui: &Ui, control: Id) -> Option<(Option<f32>, Option<f32>)> {
    let area = ui.unique_id();
    ui.ctx().viewport(|v| {
        let all = &v.this_pass.widgets;
        let own = all.get(control)?;
        let stop = |w: &&WidgetRect| {
            w.enabled && w.sense.is_focusable() && under(|id| all.get(id), area, w.id)
        };
        let stops: Vec<&WidgetRect> = all.get_layer(own.layer_id).filter(stop).collect();
        let holds = |w: &&WidgetRect| w.id != control && w.rect.contains_rect(own.rect);
        if stops.iter().any(holds) {
            return None;
        }
        let at = stops.iter().position(|w| w.id == control)?;
        let before = at.checked_sub(1).map(|n| stops[n].rect.bottom());
        let after = stops.get(at + 1).map(|w| w.rect.top());
        Some((before, after))
    })
}

#[cfg(test)]
#[path = "scroll_reveal_tests.rs"]
mod tests;
