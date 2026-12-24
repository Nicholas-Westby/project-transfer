//! Keyboard focus looks unlike the pointer by more than colour at every
//! density: a ring wider than the outline under the pointer, or, in a look
//! that draws every state's outline alike, a ring of its own round the
//! control. Each checked on what is drawn.

use super::super::{Look, Palette, visuals};
use super::around;
use super::tests::frame;
use egui::epaint::{Shape, Stroke};
use egui::{Context, Rect, pos2};

/// 1x, Windows at 125 and 150 percent, and 2x.
const DENSITIES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

/// The outlines `look` draws round the control the keyboard is on at
/// `ppp`, besides the control's own.
fn rings(look: Look, ppp: f32) -> Vec<Stroke> {
    let ctx = Context::default();
    ctx.set_pixels_per_point(ppp);
    // The density holds from the next frame.
    frame(&ctx);
    let rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(140.0, 50.0));
    let (_, on_top) = around(&ctx, look, rect);
    on_top
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r.stroke),
            _ => None,
        })
        .collect()
}

#[test]
fn focus_differs_from_the_pointer_by_more_than_colour_at_every_density() {
    for look in Look::ALL {
        for ppp in DENSITIES {
            let style = visuals::style(look, ppp);
            let w = &style.visuals.widgets;
            let (hover, focus) = (w.hovered.bg_stroke.width, w.active.bg_stroke.width);
            let ringed = !rings(look, ppp).is_empty();
            assert!(
                focus > hover || ringed,
                "{look:?} at {ppp}x: focus is {focus} wide, the pointer's {hover}, and no ring"
            );
        }
    }
}

/// A look that outlines every control as heavily in every state rings
/// the one the keyboard is on itself: its outline made heavier, and a
/// ring in the accent outside it.
#[test]
fn a_heavy_look_rings_focus_heavier_than_its_outline_at_rest() {
    let heavy: Vec<Look> = Look::ALL
        .into_iter()
        .filter(|l| visuals::form(*l).heavy)
        .collect();
    assert!(heavy.contains(&Look::Cartoon));
    for look in heavy {
        let p = Palette::look(look);
        for ppp in DENSITIES {
            let rest = visuals::style(look, ppp).visuals.widgets.inactive.bg_stroke;
            assert_eq!(rest.color, p.outline, "{look:?}: every control outlined");
            let rings = rings(look, ppp);
            let has = |color| {
                rings
                    .iter()
                    .any(|s| s.color == color && s.width >= rest.width)
            };
            assert!(
                has(p.outline),
                "{look:?} at {ppp}x: its outline made heavier, outside it: {rings:?}"
            );
            assert!(
                has(p.route),
                "{look:?} at {ppp}x: and a ring in the accent: {rings:?}"
            );
        }
    }
}

/// Two controls under each other stand 6 points apart.
#[test]
fn a_heavy_ring_leaves_a_point_to_the_control_beside_it_at_every_density() {
    for ppp in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
        for look in Look::ALL {
            let reach = super::ring_reach(look, ppp);
            assert!(reach <= 5.01, "{look:?} at {ppp}x: {reach}");
        }
    }
}
