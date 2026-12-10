//! Which sheets are open, for the keyboard and screen readers: a sheet is
//! a dialog with its title for a name, the keyboard goes into it when it
//! opens and back to what opened it when it closes, and nothing under it
//! answers. egui's modal stops the pointer and Tab at a sheet's edge, but
//! not a screen reader's click, an arrow key, or Enter on what kept focus.

use egui::{Context, Event, FocusDirection, Id, LayerId, Ui};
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
}

/// Kept in the context from frame to frame.
#[derive(Clone, Default)]
struct Sheets {
    /// Lowest first, as last drawn.
    open: Vec<Open>,
    /// The sheets shown so far this frame.
    drawn: Vec<Id>,
    /// The ones this frame shows for the first time.
    fresh: Vec<Id>,
    /// The node of the sheet being drawn, to name.
    node: Option<Id>,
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

/// Before anything is drawn: what lies under an open sheet neither takes
/// a screen reader's request nor keeps the keyboard.
pub(super) fn begin(ctx: &Context) {
    let focus = ctx.memory(|m| m.focused());
    let (under, last) = state(ctx, |s| {
        s.drawn.clear();
        s.fresh.clear();
        s.focus = focus;
        (under_top(s), s.open.last().and_then(|o| o.last))
    });
    if under.is_empty() {
        return;
    }
    let nodes: HashSet<_> = ctx.viewport(|v| {
        let layers = under.iter().flat_map(|l| v.prev_pass.widgets.get_layer(*l));
        layers.map(|w| w.id.accesskit_id()).collect()
    });
    ctx.input_mut(|i| {
        i.events.retain(|e| match e {
            Event::AccessKitActionRequest(r) => !nodes.contains(&r.target_node),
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

/// A sheet starts drawing. From the frame after it opens until the
/// keyboard has been in it, the first control it draws takes it.
pub(super) fn enter(ctx: &Context, id: Id, layer: LayerId) {
    let focused = ctx.memory(|m| m.focused());
    let pull = state(ctx, |s| {
        s.drawn.push(id);
        if !s.open.iter().any(|o| o.id == id) {
            s.fresh.push(id);
            s.open.push(Open {
                id,
                layer,
                opener: focused.or(s.focus),
                last: None,
                entered: false,
            });
        }
        // Only the top sheet: one under it stays as it was. And not in the
        // frame it opens in: the Enter that opened it would press what
        // took the keyboard.
        let new = s.fresh.contains(&id);
        s.open.last().is_some_and(|o| o.id == id && !o.entered) && !new
    });
    if !pull || focused.is_some_and(|f| layer_of(ctx, f) == Some(layer)) {
        return;
    }
    ctx.memory_mut(|m| {
        if let Some(f) = focused {
            m.surrender_focus(f);
        }
        m.move_focus(FocusDirection::Next);
    });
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
    state(ctx, |s| {
        s.node = None;
        if let (Some(f), Some(o)) = (inside, s.open.iter_mut().find(|o| o.id == id)) {
            o.entered = true;
            o.last = Some(f);
        }
    });
}

/// Once every sheet is drawn: a sheet that closed gives the keyboard back
/// to what opened it. One sheet that follows another, as a transfer's
/// steps do, hands on what opened the first.
pub(super) fn end(ctx: &Context) {
    let back = state(ctx, |s| {
        let (kept, closed): (Vec<Open>, Vec<Open>) =
            s.open.drain(..).partition(|o| s.drawn.contains(&o.id));
        let place = |o: &Open| s.drawn.iter().position(|d| *d == o.id);
        s.open = kept;
        s.open.sort_by_key(place);
        let first = closed.first()?;
        let mut handed = false;
        for o in s.open.iter_mut().filter(|o| s.fresh.contains(&o.id)) {
            o.opener = first.opener;
            handed = true;
        }
        (!handed).then_some(first.opener).flatten()
    });
    if let Some(opener) = back {
        ctx.memory_mut(|m| m.request_focus(opener));
    }
}
