//! What a tick box draws, looked at in what is drawn: its check stands
//! out from the box's fill, and in a heavy look a ticked box keeps the
//! outline every other control has.

use super::draw;
use crate::model::ThemeChoice;
use crate::ui::theme::contrast::{MARK, ratio};
use crate::ui::theme::decor::pixels::whole;
use crate::ui::theme::{self, Look, Palette, visuals};
use egui::epaint::{ColorMode, Shape};
use egui::{Color32, Context, Rect, pos2, vec2};

/// What a ticked box filled with what `fill` picks draws in `choice` at
/// `ppp`, and that fill.
fn drawn(choice: ThemeChoice, ppp: f32, fill: fn(&Palette) -> Color32) -> (Vec<Shape>, Color32) {
    let ctx = Context::default();
    ctx.set_pixels_per_point(ppp);
    theme::apply(&ctx, choice);
    let (mut shapes, mut filled) = (Vec::new(), Color32::TRANSPARENT);
    // The style a theme sets is the context's from the next frame.
    for _ in 0..2 {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let p = Palette::of(ui.ctx());
            filled = fill(&p);
            let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(24.0, 24.0));
            draw(ui, rect, 14.0, true, filled, p.muted());
        });
        // No frame is drawn, so the fonts' texture goes nowhere.
        out.textures_delta.clear();
        shapes = out.shapes.into_iter().map(|c| c.shape).collect();
    }
    (shapes, filled)
}

#[test]
fn a_ticked_box_draws_its_check_to_stand_out_from_its_fill() {
    let fills: [fn(&Palette) -> Color32; 4] =
        [|p| p.tick.fill, |p| p.added, |p| p.changed, |p| p.removed];
    for choice in ThemeChoice::ALL {
        let name = choice.name();
        for fill in fills {
            let (shapes, filled) = drawn(choice, 1.0, fill);
            let boxed = shapes
                .iter()
                .any(|s| matches!(s, Shape::Rect(r) if r.fill == filled));
            assert!(boxed, "{name}: no box filled {filled:?}");
            let checks: Vec<Color32> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Path(p) => match p.stroke.color {
                        ColorMode::Solid(c) => Some(c),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            assert_eq!(checks.len(), 1, "{name}: one check");
            let r = ratio(checks[0], filled);
            assert!(r >= MARK, "{name}: the check on {filled:?} is {r:.2}:1");
        }
    }
}

#[test]
fn a_ticked_box_keeps_its_outline_in_a_heavy_look() {
    let heavy = ThemeChoice::ALL.into_iter().filter(|c| {
        let look = Look::of(*c, egui::Theme::Dark);
        visuals::form(look).heavy
    });
    for choice in heavy {
        let look = Look::of(choice, egui::Theme::Dark);
        let p = Palette::look(look);
        let outline = visuals::form(look).outline;
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let (shapes, _) = drawn(choice, ppp, |p| p.tick.fill);
            let wide = whole(outline, ppp);
            let edged = shapes.iter().any(|s| {
                matches!(s, Shape::Rect(r) if r.stroke.color == p.outline && r.stroke.width >= wide - 1e-3)
            });
            assert!(
                edged,
                "{choice:?} at {ppp}x: a ticked box has no outline {wide} wide"
            );
        }
    }
}
