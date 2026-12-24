//! A sheet that nobody at this computer asked for, such as a proposal, can
//! come while nothing has the keyboard. Whoever uses the keyboard in it goes
//! on from the project shown once it has gone, where Enter only shows what
//! shows, and not from the window's first control.

use egui::{Context, Id, Key, LayerId};

/// Kept in the context from frame to frame.
#[derive(Clone, Default)]
struct Unasked {
    /// Of the last such sheet.
    layer: Option<LayerId>,
    /// The row of the project shown.
    row: Option<Id>,
    /// Whether Escape was pressed this frame, and the one before: egui
    /// takes the keyboard off what has it, and a sheet that it closes is
    /// gone the frame after.
    escapes: [bool; 2],
}

fn state<R>(ctx: &Context, f: impl FnOnce(&mut Unasked) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Unasked>(Id::NULL)))
}

/// Before anything is drawn.
pub(super) fn begin(ctx: &Context) {
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    state(ctx, |s| s.escapes = [escape, s.escapes[0]]);
}

/// Nobody asked for the sheet on `layer`, which is being drawn.
pub(super) fn sheet(ctx: &Context, layer: LayerId) {
    state(ctx, |s| s.layer = Some(layer));
}

/// The project shown has this `row` in the list.
pub(super) fn shown(ctx: &Context, row: Id) {
    state(ctx, |s| s.row = Some(row));
}

/// Where the keyboard goes on now that the sheet on `layer` has gone, if it
/// was such a sheet and the keyboard was used in it: `used` when something
/// in it had the keyboard to the end.
pub(super) fn next(ctx: &Context, layer: LayerId, used: bool) -> Option<Id> {
    let row = state(ctx, |s| {
        let used = used || s.escapes.contains(&true);
        s.row.filter(|_| used && s.layer == Some(layer))
    })?;
    let drawn = ctx.viewport(|v| v.this_pass.widgets.contains(row));
    drawn.then_some(row)
}
