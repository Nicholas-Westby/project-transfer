//! Whose a change is, the same everywhere: a rounded square for this
//! computer, a round mark for the other one and the two over each other for
//! what changed on both. The shapes say it without their colours.

use super::theme::Palette;
use crate::model::Direction;
use egui::{Color32, CornerRadius, Painter, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

/// How wide a mark is beside a line of text.
pub const SIZE: f32 = 12.0;

/// The room `whose` mark takes there: two over each other are wider.
pub fn room(whose: Whose) -> Vec2 {
    match whose {
        Whose::Both => vec2(SIZE + 3.0, SIZE),
        Whose::Here | Whose::There => Vec2::splat(SIZE),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Here,
    There,
    Both,
}

impl Whose {
    pub fn color(self, pal: &Palette) -> Color32 {
        match self {
            Whose::Here => pal.here,
            Whose::There => pal.there,
            Whose::Both => pal.changed,
        }
    }
}

/// The mark in `rect`, in `color`.
pub fn draw(p: &Painter, rect: Rect, whose: Whose, color: Color32) {
    let at = rect.center();
    let side = rect.width().min(rect.height());
    match whose {
        Whose::Here => {
            let square = Rect::from_center_size(at, Vec2::splat(side * 0.78));
            p.rect_filled(square, CornerRadius::same(2), color);
        }
        Whose::There => {
            p.circle_filled(at, side * 0.42, color);
        }
        Whose::Both => {
            let line = Stroke::new(1.5, color);
            let apart = vec2(side * 0.18, 0.0);
            let square = Rect::from_center_size(at - apart, Vec2::splat(side * 0.58));
            p.rect_stroke(square, CornerRadius::same(2), line, StrokeKind::Middle);
            p.circle_stroke(at + apart, side * 0.31, line);
        }
    }
}

/// Under the title of a sheet that moves files: from which computer to
/// which, with their marks.
pub fn flow(ui: &mut Ui, dir: Direction, peer: &str) {
    let here = |name: &str| (Whose::Here, name.to_string());
    let there = (Whose::There, peer.to_string());
    let ends = match dir {
        Direction::Push => [here("This computer"), there],
        Direction::Pull => [there, here(super::widgets::this_computer())],
    };
    ui.horizontal_wrapped(|ui| {
        for (i, (whose, name)) in ends.into_iter().enumerate() {
            if i > 0 {
                super::widgets::muted(ui, "to");
            }
            show(ui, whose);
            let color = whose.color(&Palette::of(ui.ctx()));
            super::widgets::colored(ui, &name, color);
        }
    });
    ui.add_space(4.0);
}

/// The mark in a row of words, which say what it stands for.
pub fn show(ui: &mut Ui, whose: Whose) {
    let (rect, _) = ui.allocate_exact_size(room(whose), Sense::hover());
    let color = whose.color(&Palette::of(ui.ctx()));
    draw(ui.painter(), rect, whose, color);
}
