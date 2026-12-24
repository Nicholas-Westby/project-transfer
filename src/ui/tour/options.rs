//! How a tour plays: with or without the voice, how fast, and whether it
//! waits and moves.

use super::icons::{self, Icon};
use crate::ui::{marks, menu, theme::Palette, tick_mark, widgets};
use egui::{Atom, Button, IdSalt, Ui, Vec2, vec2};

const RATES: [f32; 4] = [0.8, 1., 1.25, 1.5];

pub(super) struct Options {
    pub muted: bool,
    pub speed: usize,
    pub manual: bool,
    pub quiet: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            speed: 1,
            muted: false,
            manual: false,
            quiet: false,
        }
    }
}

impl Options {
    pub fn speed(&self) -> f32 {
        RATES[self.speed]
    }

    /// Mute, which is wanted at once, and the rest in a menu.
    pub fn show(&mut self, ui: &mut Ui) {
        let pal = Palette::of(ui.ctx());
        let pad = ui.spacing().button_padding.x;
        let mark = Atom::custom(IdSalt::new("mark"), Vec2::splat(icons::SIZE));
        let r = marks::choice(ui, self.muted, (mark, "Mute"));
        let icon = if self.muted { Icon::Muted } else { Icon::Sound };
        let at = r.rect.left_center() + vec2(pad + icons::SIZE / 2., 0.);
        icon.paint(ui.painter(), at, pal.ink);
        if r.clicked() {
            self.muted = !self.muted;
        }
        // Not `widgets::dropdown`, which cuts its text short: this row is
        // measured by it, to a hair.
        let chevron = Atom::custom(IdSalt::new("chevron"), vec2(9., 7.));
        let r = ui.add(Button::new(("Options", chevron)));
        let at = r.rect.right_center() - vec2(pad + 3.5, 0.);
        widgets::chevron(ui, at, true, pal.muted());
        menu::under(&r, "Options").start(self.speed).show(|ui| {
            for (at, speed) in RATES.iter().enumerate() {
                let label = match *speed {
                    1. => "Normal speed".to_owned(),
                    speed => format!("{speed}× speed"),
                };
                if marks::choice(ui, at == self.speed, label).clicked() {
                    self.speed = at;
                }
            }
            ui.separator();
            tick(ui, &mut self.manual, "Pause after each step");
            tick(ui, &mut self.quiet, "Reduce motion");
        });
    }
}

/// A checkbox in line with the words of the choices over it. It keeps its
/// outline, which a menu takes off what is in it.
fn tick(ui: &mut Ui, on: &mut bool, text: &str) {
    ui.horizontal(|ui| {
        let pad = ui.spacing().button_padding.x;
        ui.spacing_mut().item_spacing.x = 0.;
        ui.add_space(pad);
        ui.visuals_mut().widgets = ui.ctx().global_style().visuals.widgets.clone();
        tick_mark::checkbox(ui, on, text);
        ui.add_space(pad);
    });
}
