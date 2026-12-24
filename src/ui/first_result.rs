//! Enter in a search field goes on to the first result, and stays in the
//! field where nothing was found.

use egui::{Id, Key, Modifiers, Response, Ui, WidgetRect};

/// For how many seconds a second press may still be of the first one's
/// kind, before the person has seen where the keyboard went.
const TWICE: f64 = 0.5;

/// Enter in one search field.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Enter {
    /// It went down in the field and isn't up yet.
    down: bool,
    /// The result it led to, and when.
    led: Option<(Id, f64)>,
}

impl Enter {
    /// After the field `r` is drawn, a `widgets::field`.
    pub fn field(&mut self, ui: &Ui, r: &Response) {
        let pressed = ui.input(|i| i.key_pressed(Key::Enter));
        self.down = r.has_focus() && (self.down || pressed);
    }

    /// Right before the results are drawn. Returns what `lead` has to know
    /// once they are, when it is time to go on to them: with the key up, as
    /// a key held down would go on to press what it led to.
    pub fn results(&mut self, ui: &Ui) -> Option<usize> {
        let (now, held) = ui.input(|i| (i.time, i.key_down(Key::Enter)));
        if let Some((id, at)) = self.led
            && now - at < TWICE
            && ui.memory(|m| m.has_focus(id))
        {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        }
        if !self.down || held {
            return None;
        }
        self.down = false;
        Some(before(ui))
    }

    /// Gives the keyboard to the first control drawn since `before`. One
    /// that `acts`, such as Run, takes no second press of Enter right after.
    pub fn lead(&mut self, ui: &Ui, results: Option<usize>, acts: bool) {
        let Some(before) = results else {
            return;
        };
        let stop = |w: &&WidgetRect| w.enabled && w.sense.is_focusable();
        let Some(first) = drawn(ui, |all| all.skip(before).find(stop).map(|w| w.id)) else {
            return;
        };
        self.led = acts.then(|| (first, ui.input(|i| i.time)));
        ui.memory_mut(|m| m.request_focus(first));
        ui.ctx().request_repaint();
    }
}

/// What `lead` has to know once what it leads to is drawn.
pub(super) fn before(ui: &Ui) -> usize {
    drawn(ui, |all| all.count())
}

/// What `find` makes of all that was drawn so far on the layer of `ui`.
fn drawn<R>(ui: &Ui, find: impl FnOnce(&mut dyn Iterator<Item = &WidgetRect>) -> R) -> R {
    let layer = ui.layer_id();
    ui.ctx()
        .viewport(|v| find(&mut v.this_pass.widgets.get_layer(layer)))
}
