//! Accept, for an item and for all of them: it takes no click or key
//! until what it accepts has shown as it is for a second, so that a click
//! or a key meant for what was there before lands on nothing. Meanwhile
//! the keyboard still reaches it, so the order it goes in stays the same,
//! and it says it is off and why. One that can't accept at all is off and
//! takes no keyboard, as every control that is off.

use super::super::theme::{self, Palette};
use super::super::{said, tips, widgets};
use super::item::Asked;
use super::seen::{SETTLING, Seen};
use egui::{Button, Event, Key, Response, RichText, Sense, Ui};
use std::time::Duration;

/// What keeps an Accept from taking a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    /// What it accepts showed or changed less than a second ago.
    Settling,
    /// It can't be accepted as it is, for this reason.
    Cannot(String),
    /// Not before another item, for this reason. Accepting all of them
    /// accepts that one first.
    Later(String),
}

/// Whether the item at `at` has shown as `looks` for a second. That second
/// starts once someone can see it: not before the window comes to the
/// front, nor before some of it is `in_sight`.
pub(super) fn settled(
    ui: &Ui,
    a: &Asked,
    seen: &mut Seen,
    at: usize,
    looks: u64,
    in_sight: bool,
) -> bool {
    if !a.in_front {
        return false;
    }
    match seen.settled((a.id, at), looks, a.now, in_sight) {
        Ok(()) => true,
        Err(left) => {
            if let Some(left) = left {
                let left = Duration::from_secs_f64(left);
                ui.ctx().request_repaint_after(left);
            }
            false
        }
    }
}

/// An Accept that shows `words`, named `name`, the main button's fill if
/// `filled`. Whether it was pressed.
pub fn accept(ui: &mut Ui, words: &str, name: &str, filled: bool, stop: Option<&Stop>) -> bool {
    let pal = Palette::of(ui.ctx());
    let button = match filled {
        true => Button::new(RichText::new(words).color(pal.primary.text).strong())
            .corner_radius(theme::form(ui.ctx()).radius),
        false => Button::new(words),
    };
    let add = |ui: &mut Ui| -> Response {
        match stop {
            None => ui.add(button),
            Some(Stop::Cannot(_) | Stop::Later(_)) => ui.add_enabled(false, button),
            Some(Stop::Settling) => {
                // As `Ui::disable` draws it, for this one control.
                let opacity = ui.opacity();
                ui.multiply_opacity(ui.visuals().disabled_alpha());
                let r = ui.add(button.sense(Sense::focusable_noninteractive()));
                ui.set_opacity(opacity);
                ui.ctx().accesskit_node_builder(r.id, |n| n.set_disabled());
                r
            }
        }
    };
    let r = match filled {
        true => widgets::glowing(ui, pal.primary, add),
        false => add(ui),
    };
    let r = said::named(r, name);
    let r = match stop {
        None => r,
        Some(Stop::Settling) => tips::off(r, SETTLING),
        Some(Stop::Cannot(why) | Stop::Later(why)) => tips::off(r, why.as_str()),
    };
    stop.is_none() && pressed(&r)
}

/// A decision or a switch to another item can put a different button
/// under a second click. Holding Enter during the delay is no decision.
pub fn pressed(r: &Response) -> bool {
    r.clicked()
        && !r.double_clicked()
        && !r.triple_clicked()
        && !r.ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        repeat: true,
                        ..
                    }
                )
            })
        })
}
