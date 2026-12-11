//! What the drawing makes once and keeps: textures for the patterns it
//! tiles and meshes for the shapes it repeats, per look, pattern, size and
//! density. Made again only when one of those changes, so a frame costs
//! the same however long the window has been open.

use super::super::Look;
use super::pixels;
use egui::epaint::{Mesh, RectShape};
use egui::{
    Color32, ColorImage, Context, CornerRadius, Id, Painter, Pos2, Rect, Shape, TextureHandle,
    TextureId, TextureOptions, TextureWrapMode, Vec2, pos2,
};
use std::collections::HashMap;
use std::sync::Arc;

#[path = "cache_meshes.rs"]
mod meshes;
pub use meshes::{mesh, placed, sized};

type Key = (Look, &'static str, u32);

/// What a mesh is made for besides its look, name and density: a place,
/// a size, a point along an edge.
type For = [u32; 6];

/// Where a sized mesh is moved to.
type At = [u32; 2];

#[derive(Clone, Default)]
struct Kept {
    textures: HashMap<Key, (TextureHandle, [usize; 2])>,
    /// The last two densities the window was at, the latest first: a
    /// window moved back to the screen it came from finds its textures.
    densities: [u32; 2],
    /// Made for one size, each with the pass it was last drawn in.
    sized: HashMap<(Key, For), (TextureHandle, [usize; 2], u64)>,
    /// Each with the pass it was last drawn in.
    meshes: HashMap<(Key, For), (Arc<Mesh>, u64)>,
    /// Sized meshes moved onto their places, each with the pass it was
    /// last drawn in there.
    moved: HashMap<(Key, For, At), (Arc<Mesh>, u64)>,
    made: usize,
}

/// The density of a texture made for none: one texel a point, drawn
/// smoothed at every density. No density's bits are these, as none is 0.
const ANY: u32 = 0;

/// How many passes a mesh is kept undrawn: one for a size the window no
/// longer has, or a place a row has scrolled away from, is let go.
const KEPT: u64 = 120;

/// Hard edges stay hard: each texel is one pixel, never smoothed.
const CRISP: TextureOptions = TextureOptions {
    magnification: egui::TextureFilter::Nearest,
    minification: egui::TextureFilter::Nearest,
    wrap_mode: TextureWrapMode::Repeat,
    mipmap_mode: None,
};

/// A soft pattern is smoothed to whatever size it is drawn.
const SOFT: TextureOptions = TextureOptions {
    magnification: egui::TextureFilter::Linear,
    minification: egui::TextureFilter::Linear,
    ..CRISP
};

fn id() -> Id {
    Id::unique("decor kept")
}

fn kept<R>(ctx: &Context, f: impl FnOnce(&mut Kept) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Kept>(id())))
}

/// How many textures and meshes the drawing has made in `ctx` so far.
pub fn made(ctx: &Context) -> usize {
    kept(ctx, |k| k.made)
}

/// The texture `name` of `look` at the window's density, made by `make`
/// the first time; with its size in texels.
pub fn texture(
    ctx: &Context,
    look: Look,
    name: &'static str,
    make: impl FnOnce(f32) -> ColorImage,
) -> (TextureId, [usize; 2]) {
    let ppp = ctx.pixels_per_point();
    let key = (look, name, ppp.to_bits());
    if let Some(kept) = kept(ctx, |k| {
        if k.densities[0] != key.2 {
            k.densities = [key.2, k.densities[0]];
        }
        k.textures.get(&key).map(|(t, size)| (t.id(), *size))
    }) {
        return kept;
    }
    let image = make(ppp);
    let size = image.resolution();
    let handle = ctx.load_texture(format!("{name} of {look:?} at {ppp}"), image, CRISP);
    let made = (handle.id(), size);
    kept(ctx, |k| {
        // A density before the last two is of no more use: let its textures
        // go. A look no longer shown keeps its own till then, which a theme
        // changed back finds.
        let keep = k.densities;
        k.textures
            .retain(|(_, _, p), _| *p == ANY || keep.contains(p));
        // A mesh may hold one of those textures: it goes with them, or it
        // would name a texture let go once the window is back at its
        // density, as zooming in and out quickly brings it.
        k.meshes.retain(|((_, _, p), _), _| keep.contains(p));
        k.moved.retain(|((_, _, p), _, _), _| keep.contains(p));
        k.textures.insert(key, (handle, size));
        k.made += 1;
    });
    made
}

/// The texture `name` of `look`, made once by `make` at one texel a point
/// and drawn smoothed at every density (`tile_soft`), with its size in
/// texels: a soft pattern, such as dust, need not lie on the pixels, and
/// is then neither made again for each density nor larger at a high one.
pub fn soft_texture(
    ctx: &Context,
    look: Look,
    name: &'static str,
    make: impl FnOnce() -> ColorImage,
) -> (TextureId, [usize; 2]) {
    let key = (look, name, ANY);
    if let Some(kept) = kept(ctx, |k| {
        k.textures.get(&key).map(|(t, size)| (t.id(), *size))
    }) {
        return kept;
    }
    let image = make();
    let size = image.resolution();
    let handle = ctx.load_texture(format!("{name} of {look:?}"), image, SOFT);
    let made = (handle.id(), size);
    kept(ctx, |k| {
        k.textures.insert(key, (handle, size));
        k.made += 1;
    });
    made
}

/// The texture `name` of `look` for what `what` says, such as a width, at
/// the window's density, made by `make` the first time; with its size in
/// texels. Kept while it is drawn, as a mesh is.
pub fn sized_texture(
    ctx: &Context,
    look: Look,
    name: &'static str,
    what: &[f32],
    make: impl FnOnce(f32) -> ColorImage,
) -> (TextureId, [usize; 2]) {
    let ppp = ctx.pixels_per_point();
    let key = ((look, name, ppp.to_bits()), bits(what));
    let now = ctx.cumulative_pass_nr();
    let found = kept(ctx, |k| {
        k.sized.get_mut(&key).map(|(t, size, used)| {
            *used = now;
            (t.id(), *size)
        })
    });
    found.unwrap_or_else(|| {
        let image = make(ppp);
        let size = image.resolution();
        let handle = ctx.load_texture(format!("{name} of {look:?} at {ppp}"), image, CRISP);
        let made = (handle.id(), size);
        kept(ctx, |k| {
            k.sized.retain(|_, (_, _, used)| *used + KEPT >= now);
            k.sized.insert(key, (handle, size, now));
            k.made += 1;
        });
        made
    })
}

fn bits(what: &[f32]) -> For {
    // A seventh would be dropped, and the key shared with others'.
    debug_assert!(what.len() <= 6, "{} values for a key of six", what.len());
    let mut bits = [0; 6];
    for (b, v) in bits.iter_mut().zip(what) {
        *b = v.to_bits();
    }
    bits
}

/// `rect` tiled with a texture of `size` texels, one texel to a pixel, in
/// a single rectangle, the pattern starting at `origin`: the window's
/// corner, so it runs on unbroken from one part to the next, or a part's
/// own, so it lines up with what is in it.
pub fn tile(
    painter: &Painter,
    rect: Rect,
    texture: (TextureId, [usize; 2]),
    origin: Pos2,
    tint: Color32,
) -> Shape {
    let ppp = painter.pixels_per_point();
    tiled(painter, rect, texture, origin, tint, ppp)
}

/// `tile` for a texture made at one texel a point (`soft_texture`).
pub fn tile_soft(
    painter: &Painter,
    rect: Rect,
    texture: (TextureId, [usize; 2]),
    origin: Pos2,
    tint: Color32,
) -> Shape {
    tiled(painter, rect, texture, origin, tint, 1.0)
}

/// `rect` tiled with a texture of `size` texels, `per_point` to a point.
fn tiled(
    painter: &Painter,
    rect: Rect,
    (tex, size): (TextureId, [usize; 2]),
    origin: Pos2,
    tint: Color32,
    per_point: f32,
) -> Shape {
    let ppp = painter.pixels_per_point();
    let r = pixels::snap_rect(rect, ppp);
    let o = pos2(pixels::snap(origin.x, ppp), pixels::snap(origin.y, ppp));
    let texels = Vec2::new(size[0] as f32, size[1] as f32) / per_point;
    let uv = |p: Pos2| pos2((p.x - o.x) / texels.x, (p.y - o.y) / texels.y);
    let uv = Rect::from_min_max(uv(r.min), uv(r.max));
    RectShape::filled(r, CornerRadius::ZERO, tint)
        .with_texture(tex, uv)
        .into()
}
