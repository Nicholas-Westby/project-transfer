//! Accept, for an item and for all of them: it takes no click or key
//! until what it accepts has shown as it is for a second, so that a click
//! or a key meant for what was there before lands on nothing. Meanwhile
//! the keyboard still reaches it, so the order it goes in stays the same,
//! and it says it is off and why. One that can't accept at all is off and
//! takes no keyboard, as every control that is off.

use super::super::theme::{self, Palette};
use super::super::{said, tips, widgets};
use super::seen::SETTLING;
use egui::{Button, Response, RichText, Sense, Ui};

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
        true => widgets::glowing(ui, |ui| widgets::with_fill(ui, pal.primary, add)),
        false => add(ui),
    };
    let r = said::named(r, name);
    let r = match stop {
        None => r,
        Some(Stop::Settling) => tips::off(r, SETTLING),
        Some(Stop::Cannot(why) | Stop::Later(why)) => tips::off(r, why.as_str()),
    };
    r.clicked()
}
