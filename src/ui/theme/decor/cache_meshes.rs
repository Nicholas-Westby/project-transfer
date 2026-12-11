//! The meshes the drawing keeps: made once for a look, name, size and
//! density, and moved onto where they are drawn.

use super::super::Look;
use super::{KEPT, bits, kept, pixels};
use egui::epaint::Mesh;
use egui::{Context, Rect, Shape, Vec2};
use std::sync::Arc;

/// The mesh `name` of `look` for what `what` says, at the window's
/// density, made by `make` the first time.
pub fn mesh(
    ctx: &Context,
    look: Look,
    name: &'static str,
    what: &[f32],
    make: impl FnOnce(f32) -> Mesh,
) -> Arc<Mesh> {
    let ppp = ctx.pixels_per_point();
    let key = ((look, name, ppp.to_bits()), bits(what));
    let now = ctx.cumulative_pass_nr();
    let found = kept(ctx, |k| {
        k.meshes.get_mut(&key).map(|(m, used)| {
            *used = now;
            m.clone()
        })
    });
    found.unwrap_or_else(|| {
        let made = Arc::new(make(ppp));
        kept(ctx, |k| {
            k.meshes.retain(|_, (_, used)| *used + KEPT >= now);
            k.meshes.insert(key, (made.clone(), now));
            k.made += 1;
        });
        made
    })
}

/// A mesh made for `rect`, where it is.
pub fn placed(
    ctx: &Context,
    look: Look,
    name: &'static str,
    rect: Rect,
    make: impl FnOnce(Rect, f32) -> Mesh,
) -> Shape {
    let at = [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    Shape::Mesh(mesh(ctx, look, name, &at, |ppp| make(rect, ppp)))
}

/// A mesh made once for `rect`'s size, round the origin, and moved onto
/// it, on the pixel grid: what goes round something that scrolls is made
/// once, not once for every place it passes. The copy moved onto a place
/// is kept while it is drawn there, so a still window copies nothing, and
/// one that scrolls copies what moves once a frame.
pub fn sized(
    ctx: &Context,
    look: Look,
    name: &'static str,
    rect: Rect,
    make: impl FnOnce(Vec2, f32) -> Mesh,
) -> Shape {
    let ppp = ctx.pixels_per_point();
    let r = pixels::snap_rect(rect, ppp);
    let what = [r.width(), r.height()];
    let made = mesh(ctx, look, name, &what, |_| make(r.size(), ppp));
    let at = [r.min.x.to_bits(), r.min.y.to_bits()];
    let key = ((look, name, ppp.to_bits()), bits(&what), at);
    let now = ctx.cumulative_pass_nr();
    let here = kept(ctx, |k| {
        k.moved.get_mut(&key).map(|(m, used)| {
            *used = now;
            m.clone()
        })
    });
    Shape::Mesh(here.unwrap_or_else(|| {
        let mut m = (*made).clone();
        m.translate(r.min.to_vec2());
        let m = Arc::new(m);
        kept(ctx, |k| {
            // Copies for a place not drawn at in this pass or the last are
            // let go: what scrolls leaves a place each frame.
            k.moved.retain(|_, (_, used)| *used + 1 >= now);
            k.moved.insert(key, (m.clone(), now));
        });
        m
    }))
}
