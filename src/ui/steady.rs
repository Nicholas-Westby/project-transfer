//! Room that is kept while something is still read, so that nothing moves
//! once it is there: not under whoever looks at it, and not under a click on
//! its way.

use egui::{Id, Ui};

/// How tall something was.
#[derive(Clone, Copy)]
struct Was {
    /// The opening it was in, or the frame.
    at: u64,
    wide: f32,
    tall: f32,
}

fn was(ui: &Ui, id: Id) -> Option<Was> {
    let wide = ui.available_width();
    let was: Option<Was> = ui.data(|d| d.get_temp(id));
    // In a window of another size everything has another place anyway.
    was.filter(|w| w.wide == wide)
}

/// Draws `add`, the part `what` over the copies of a file in the opening
/// `opened` of the viewer. While it `waits` for one of them, `add` is to take
/// the room it will need, and from then on the part is no less tall.
pub fn part(
    ui: &mut Ui,
    what: &'static str,
    (opened, waits): (u64, bool),
    add: impl FnOnce(&mut Ui),
) {
    let id = Id::unique(("room kept over the copies of a file", what));
    let wide = ui.available_width();
    let top = ui.cursor().top();
    add(ui);
    let tall = ui.cursor().top() - top;
    if waits {
        let at = opened;
        ui.data_mut(|d| d.insert_temp(id, Was { at, wide, tall }));
        return;
    }
    if let Some(was) = was(ui, id).filter(|w| w.at == opened && w.tall > tall) {
        ui.add_space(was.tall - tall);
    }
}

/// Draws `add`, the body `what` of a sheet that shows one thing after the
/// other. While the next one `loads` it is as tall as the one before was, but
/// no taller than `room`.
pub fn body<R>(
    ui: &mut Ui,
    what: &'static str,
    (loads, room): (bool, f32),
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let id = Id::unique(("how tall a sheet's body was", what));
    let wide = ui.available_width();
    let top = ui.cursor().top();
    // Heights go to where the next thing is, which is a little further.
    let room = room + ui.spacing().item_spacing.y;
    let r = add(ui);
    let mut tall = ui.cursor().top() - top;
    let at = ui.ctx().cumulative_frame_nr();
    if loads {
        // Of a sheet that was closed meanwhile nothing is in sight.
        let before = was(ui, id).filter(|w| w.at + 1 >= at && w.tall.min(room) > tall);
        let Some(before) = before else {
            return r;
        };
        ui.add_space(before.tall.min(room) - tall);
        tall = before.tall;
    }
    ui.data_mut(|d| d.insert_temp(id, Was { at, wide, tall }));
    r
}

#[cfg(test)]
#[path = "steady_tests.rs"]
mod tests;
