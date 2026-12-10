//! A preview's list by keyboard. Tab stops once on a list, however many
//! lines it has. There Up, Down, Page Up, Page Down, Home and End move a
//! current line, Space ticks or unticks it and Enter opens its file; Tab
//! goes on to its "Ignore…". Screen readers hear a list, and which line
//! the keyboard is on.

use egui::{Context, Event, EventFilter, Id, Key, Ui};

/// What the keys do: on the sheet while a list has the keyboard, and with
/// the list for screen readers.
pub(super) const KEYS: &str =
    "Up and Down move through the lines. Space ticks or unticks one. Enter opens its file.";

/// How many lines Page Up and Page Down move by.
const PAGE: usize = 10;

/// What a key asks of the current line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Tick,
    Open,
}

/// Where the keyboard is in a list, this frame.
#[derive(Clone, Copy)]
pub(super) struct Keys {
    /// Which of the lines that do something is the current one.
    current: usize,
    focused: bool,
    press: Option<Press>,
    moved: bool,
}

/// What the keyboard makes of one line.
#[derive(Clone, Copy, Default)]
pub(super) struct At {
    /// The line the keys act on. Tab stops at its "Ignore…".
    pub current: bool,
    /// The list has the keyboard and this is its line: it shows a ring and
    /// its "Ignore…".
    pub focused: bool,
    pub press: Option<Press>,
    /// The keyboard just came to it: bring it into view.
    pub reveal: bool,
}

fn in_use_id() -> Id {
    Id::unique("a preview's list has the keyboard")
}

/// Whether a list has had the keyboard since this was last asked. The
/// sheet then says what the keys do where it says what a click does.
pub(super) fn in_use(ctx: &Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(in_use_id()))
        .is_some()
}

impl Keys {
    /// Reads this frame's keys for the list that `ui` is, which has `count`
    /// lines that do something.
    pub(super) fn read(ui: &Ui, count: usize) -> Keys {
        let list = ui.unique_id();
        let last = count.saturating_sub(1);
        let kept: Option<usize> = ui.data(|d| d.get_temp(list));
        let was = kept.unwrap_or(0).min(last);
        let (mut current, mut press) = (was, None);
        let r = ui.response();
        let focused = r.has_focus();
        if focused {
            // The arrows move the line, not the keyboard to another control.
            let arrows = EventFilter {
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(list, arrows));
            if r.gained_focus() {
                // egui holds the arrows from the frame after the keyboard
                // came: have that frame now, before the next key.
                ui.ctx().request_repaint();
            }
            for (key, repeat) in pressed(ui) {
                match key {
                    Key::ArrowDown => current = (current + 1).min(last),
                    Key::ArrowUp => current = current.saturating_sub(1),
                    Key::PageDown => current = (current + PAGE).min(last),
                    Key::PageUp => current = current.saturating_sub(PAGE),
                    Key::Home => current = 0,
                    Key::End => current = last,
                    Key::Space if !repeat => press = Some(Press::Tick),
                    Key::Enter if !repeat => press = Some(Press::Open),
                    _ => {}
                }
            }
            ui.data_mut(|d| {
                d.insert_temp(list, current);
                d.insert_temp(in_use_id(), true);
            });
        }
        Keys {
            current,
            focused,
            press,
            moved: r.gained_focus() || current != was,
        }
    }

    /// What the `n`th line that does something is to the keyboard.
    pub(super) fn at(&self, n: usize) -> At {
        let current = n == self.current;
        At {
            current,
            focused: current && self.focused,
            press: self.press.filter(|_| current),
            reveal: current && self.focused && self.moved,
        }
    }
}

/// The keys pressed this frame with nothing held, in order, and whether
/// each is one a held key repeats.
fn pressed(ui: &Ui) -> Vec<(Key, bool)> {
    let plain = |e: &Event| match e {
        Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } if modifiers.is_none() => Some((*key, *repeat)),
        _ => None,
    };
    ui.input(|i| i.events.iter().filter_map(plain).collect())
}
