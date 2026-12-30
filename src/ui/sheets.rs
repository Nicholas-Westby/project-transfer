//! Which sheets are open, for the keyboard and screen readers: a sheet is
//! a dialog with its title for a name, the keyboard goes into it when it
//! opens and back to what opened it when it closes, and nothing under it
//! answers. egui's modal stops the pointer and Tab at a sheet's edge, but
//! not a screen reader's click, an arrow key, or Enter on what kept focus.

use super::unasked;
use egui::accesskit::Action;
use egui::{Context, Event, FocusDirection, Id, Key, LayerId, Ui};
use std::collections::HashSet;

#[derive(Clone)]
struct Open {
    id: Id,
    layer: LayerId,
    /// What had the keyboard when the sheet opened.
    opener: Option<Id>,
    /// What in the sheet had it last.
    last: Option<Id>,
    /// The keyboard has been inside.
    entered: bool,
    /// Where to give the keyboard back to once it shows: it came back
    /// after giving way to another sheet.
    restore: Option<Id>,
    /// It came back so.
    returned: bool,
    /// What the keyboard was put on while the sheet was still being filled
    /// (`fills`), and whether it is whole since.
    waits: Option<(Id, bool)>,
    /// Where the keyboard starts, if not at its first control (`starts_at`).
    start: Option<Id>,
    /// A key that presses has been held down since before it opened.
    held: bool,
}

/// A sheet that gave way to another, as Settings does to a type's editor,
/// and comes back when that one closes.
#[derive(Clone)]
struct Away {
    id: Id,
    /// What in it had the keyboard last.
    last: Option<Id>,
    /// A click sent it away: the keyboard wasn't on what was clicked.
    by_click: bool,
}

/// Kept in the context from frame to frame.
#[derive(Clone, Default)]
struct Sheets {
    /// Sheets that gave way to another, most recent last.
    away: Vec<Away>,
    /// Whether the pointer clicked this frame, and the one before: a sheet
    /// gives way to another the frame after the click that asked for it.
    clicks: [bool; 2],
    /// Lowest first, as last drawn.
    open: Vec<Open>,
    /// The sheets shown so far this frame.
    drawn: Vec<Id>,
    /// The ones this frame shows for the first time.
    fresh: Vec<Id>,
    /// The node of the sheet being drawn, to name.
    node: Option<Id>,
    /// The sheet being drawn, or the next one, is still being filled.
    fills: bool,
    /// The keyboard goes to the next control the sheet being drawn has.
    pulls: bool,
    /// What had the keyboard as the frame began. A button that starts
    /// something is often off, and so without the keyboard, by the time
    /// the sheet it opened is drawn.
    focus: Option<Id>,
}

fn state<R>(ctx: &Context, f: impl FnOnce(&mut Sheets) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Sheets>(Id::NULL)))
}

/// The layer `id` was last drawn on, this frame or the one before.
fn layer_of(ctx: &Context, id: Id) -> Option<LayerId> {
    ctx.viewport(|v| {
        let now = v.this_pass.widgets.get(id);
        now.or_else(|| v.prev_pass.widgets.get(id))
            .map(|w| w.layer_id)
    })
}

/// The layers under the top sheet: the window, and any sheet beneath.
fn under_top(s: &Sheets) -> Vec<LayerId> {
    let Some((_, lower)) = s.open.split_last() else {
        return Vec::new();
    };
    let mut layers = vec![LayerId::background()];
    layers.extend(lower.iter().map(|o| o.layer));
    layers
}

/// Whether a key that presses a control is down.
fn pressing(ctx: &Context) -> bool {
    ctx.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
}

/// Whether a control was pressed in this frame by such a key, not one that
/// is only still down, or by a screen reader.
fn presses(ctx: &Context) -> bool {
    let press = |e: &Event| match e {
        Event::Key {
            key: Key::Enter | Key::Space,
            pressed,
            repeat,
            ..
        } => *pressed && !repeat,
        Event::AccessKitActionRequest(r) => r.action == Action::Click,
        _ => false,
    };
    ctx.input(|i| i.events.iter().any(press))
}

/// Before anything is drawn: what lies under an open sheet neither takes
/// a screen reader's request nor keeps the keyboard, and a key that is
/// held down since it opened the sheet presses nothing in it.
pub(super) fn begin(ctx: &Context) {
    unasked::begin(ctx);
    let focus = ctx.memory(|m| m.focused());
    let click = ctx.input(|i| i.pointer.any_click());
    let (under, last) = state(ctx, |s| {
        s.drawn.clear();
        s.fresh.clear();
        s.focus = focus;
        s.clicks = [click, s.clicks[0]];
        (under_top(s), s.open.last().and_then(|o| o.last))
    });
    if under.is_empty() {
        return;
    }
    let down = pressing(ctx);
    let held = state(ctx, |s| {
        s.open.last_mut().is_some_and(|o| {
            o.held &= down;
            o.held
        })
    });
    let nodes: HashSet<_> = ctx.viewport(|v| {
        let layers = under.iter().flat_map(|l| v.prev_pass.widgets.get_layer(*l));
        layers.map(|w| w.id.accesskit_id()).collect()
    });
    ctx.input_mut(|i| {
        i.events.retain(|e| match e {
            Event::AccessKitActionRequest(r) => !nodes.contains(&r.target_node),
            Event::Key {
                key: Key::Enter | Key::Space,
                repeat: true,
                ..
            } => !held,
            _ => true,
        });
    });
    // An arrow key looks for the nearest control, which may be under the
    // sheet, and Enter would press it.
    let strayed = ctx.memory(|m| m.focused()).filter(|f| {
        let layer = layer_of(ctx, *f);
        layer.is_some_and(|l| under.contains(&l))
    });
    if let Some(f) = strayed {
        ctx.memory_mut(|m| match last {
            Some(last) => m.request_focus(last),
            None => m.surrender_focus(f),
        });
    }
}

/// Whether a sheet shows, as of the frame before.
pub(super) fn any(ctx: &Context) -> bool {
    state(ctx, |s| !s.open.is_empty())
}

/// Says before a sheet is drawn whether what it is for is still to come,
/// such as a file that is being read. The keyboard waits on what there is
/// until then, and unless someone moved it, goes where it starts in a sheet
/// that has it all from the first.
pub(super) fn fills(ctx: &Context, fills: bool) {
    state(ctx, |s| s.fills = fills);
}

/// A sheet starts drawing. From the frame after it opens until the
/// keyboard has been in it, the first control it draws takes it, or the one
/// it starts at.
pub(super) fn enter(ctx: &Context, id: Id, layer: LayerId) {
    let focused = ctx.memory(|m| m.focused());
    // A click opened it: what the pointer pressed takes no keyboard, and
    // what had it then was dropped by the click. Giving the keyboard back
    // there would scroll a sheet under it away from where the click was.
    let clicked = ctx.input(|i| i.pointer.any_click());
    let held = pressing(ctx);
    let (pull, start, back, waited) = state(ctx, |s| {
        s.pulls = false;
        s.drawn.push(id);
        if !s.open.iter().any(|o| o.id == id) {
            s.fresh.push(id);
            // One that gave way comes back as it was left, and with the
            // keyboard where it was, unless a click sent it away.
            let away = s.away.iter().rposition(|a| a.id == id);
            let away = away.map(|n| s.away.remove(n));
            let restore = away.as_ref().filter(|a| !a.by_click).and_then(|a| a.last);
            s.open.push(Open {
                id,
                layer,
                opener: match clicked {
                    true => None,
                    false => focused.or(s.focus),
                },
                last: away.as_ref().and_then(|a| a.last),
                entered: away.is_some(),
                restore,
                returned: away.is_some(),
                waits: None,
                start: None,
                held,
            });
        }
        // Only the top sheet: one under it stays as it was. And not in the
        // frame it opens in: the Enter that opened it would press what
        // took the keyboard.
        let new = s.fresh.contains(&id);
        let pull = s.open.last().is_some_and(|o| o.id == id && !o.entered) && !new;
        // Not in the frame it comes back in, which egui draws unseen and
        // where nothing takes the keyboard.
        let open = s.open.iter_mut().find(|o| o.id == id);
        let Some(o) = open.filter(|_| !new) else {
            return (pull, None, None, None);
        };
        // Not in the first frame it is whole, which is still laid out.
        let waited = o.waits.take_if(|(_, whole)| *whole).map(|(id, _)| id);
        (pull, o.start.take(), o.restore.take(), waited)
    });
    if let Some(last) = back {
        ctx.memory_mut(|m| m.request_focus(last));
    }
    let stays = |f: Id| layer_of(ctx, f) == Some(layer) && waited != Some(f);
    if !pull || focused.is_some_and(stays) {
        return;
    }
    ctx.memory_mut(|m| {
        if let Some(f) = focused {
            m.surrender_focus(f);
        }
        match start {
            Some(start) => m.request_focus(start),
            None => m.move_focus(FocusDirection::Next),
        }
    });
    state(ctx, |s| s.pulls = start.is_none());
}

/// Has the keyboard start on `control` when the sheet being drawn opens,
/// for one whose first control is a text field: that one takes the keys
/// that scroll the sheet.
pub(super) fn starts_at(ctx: &Context, control: Id) {
    state(ctx, |s| {
        let drawn = s.drawn.last().copied();
        if let Some(o) = s.open.iter_mut().find(|o| Some(o.id) == drawn) {
            o.start = Some(control);
        }
    });
}

/// Draws `add`, the first controls of a sheet, which lead away from what it
/// was opened for: the keyboard starts on the one after them.
pub(super) fn starts_past<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pulls = state(ui.ctx(), |s| s.pulls);
    if !pulls {
        return add(ui);
    }
    let ctx = ui.ctx().clone();
    let goes = |way| ctx.memory_mut(|m| m.move_focus(way));
    goes(FocusDirection::None);
    let r = add(ui);
    goes(FocusDirection::Next);
    r
}

/// Whether the sheet being drawn opens this frame. One that comes back
/// after it gave way to another doesn't: it is as it was left.
pub(super) fn opens(ctx: &Context) -> bool {
    state(ctx, |s| {
        let new = s.drawn.last().filter(|id| s.fresh.contains(id));
        let open = new.and_then(|id| s.open.iter().find(|o| o.id == *id));
        open.is_some_and(|o| !o.entered)
    })
}

/// Notes which node the sheet being drawn is: the one egui's modal makes
/// a dialog, without a name.
pub(super) fn node(ui: &Ui) {
    let modal = |s: &&egui::UiStack| s.kind() == Some(egui::UiKind::Modal);
    let found = ui.stack().iter().find(modal).map(|s| s.unique_id);
    state(ui.ctx(), |s| s.node = found);
}

/// Names the sheet being drawn after its title, the widget `title`.
pub(super) fn named_by(ctx: &Context, title: Id) {
    let Some(node) = state(ctx, |s| s.node) else {
        return;
    };
    ctx.accesskit_node_builder(node, |n| {
        n.set_modal();
        n.push_labelled_by(title.accesskit_id());
    });
}

/// A sheet is drawn: notes what in it has the keyboard.
pub(super) fn leave(ctx: &Context, id: Id, layer: LayerId) {
    let inside = ctx
        .memory(|m| m.focused())
        .filter(|f| layer_of(ctx, *f) == Some(layer));
    let pressed = presses(ctx);
    state(ctx, |s| {
        s.node = None;
        s.pulls = false;
        let fills = std::mem::take(&mut s.fills);
        if let (Some(f), Some(o)) = (inside, s.open.iter_mut().find(|o| o.id == id)) {
            // Whoever pressed something in it goes on from there, even if
            // more of the sheet is still to come.
            if pressed {
                (o.waits, o.entered) = (None, true);
            }
            match &mut o.waits {
                Some((_, whole)) => *whole = !fills,
                None if fills && !o.entered => o.waits = Some((f, false)),
                None => o.entered = true,
            }
            o.last = Some(f);
        }
    });
}

/// Once every sheet is drawn: a sheet that closed gives the keyboard back
/// to what opened it. One sheet that follows another, as a transfer's
/// steps do, hands on what opened the first. Where nothing did, one that
/// nobody asked for has a place of its own to go on from (`unasked`).
pub(super) fn end(ctx: &Context) {
    let closed = state(ctx, |s| {
        let (kept, closed): (Vec<Open>, Vec<Open>) =
            s.open.drain(..).partition(|o| s.drawn.contains(&o.id));
        let place = |o: &Open| s.drawn.iter().position(|d| *d == o.id);
        s.open = kept;
        s.open.sort_by_key(place);
        let first = closed.first()?;
        let (mut handed, mut returned) = (false, false);
        for o in s.open.iter_mut().filter(|o| s.fresh.contains(&o.id)) {
            o.opener = first.opener;
            handed = true;
            returned |= o.returned;
        }
        // The sheet that another comes back from is done: opened again, it
        // starts anew.
        if handed && !returned {
            let by_click = s.clicks.contains(&true);
            let gone = closed.iter().map(|o| Away {
                id: o.id,
                last: o.last,
                by_click,
            });
            s.away.extend(gone);
        } else if s.open.is_empty() {
            s.away.clear();
        }
        // A click takes the keyboard off what has it.
        let used = s.focus.is_some() && s.focus == first.last;
        (!handed).then_some((first.opener, first.layer, used))
    });
    let Some((opener, layer, used)) = closed else {
        return;
    };
    // The window under it is drawn by now: a button that went with what the
    // sheet was about, as the one for messages does with the last of them,
    // is no place to go back to.
    let here = opener.filter(|o| ctx.viewport(|v| v.this_pass.widgets.contains(*o)));
    let to = here.or_else(|| unasked::next(ctx, layer, used));
    if let Some(to) = to.or(opener) {
        ctx.memory_mut(|m| m.request_focus(to));
        // In the next frame one that is gone or off hands it on to something
        // near (`focus::watch`).
        ctx.request_repaint();
    }
}

/// The sheets drawn so far this frame besides `id`, lowest first.
pub(super) fn besides(ctx: &Context, id: Id) -> Vec<Id> {
    let others = |s: &mut Sheets| s.drawn.iter().copied().filter(|d| *d != id).collect();
    state(ctx, others)
}

/// Whether a sheet other than `id` was drawn so far this frame, which one
/// that nobody here asked for waits behind rather than covers.
pub(super) fn others_drawn(ctx: &Context, id: Id) -> bool {
    state(ctx, |s| s.drawn.iter().any(|d| *d != id))
}
