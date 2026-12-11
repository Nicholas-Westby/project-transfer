//! The drawing's groundwork: lengths on whole pixels, a tiled texture
//! one texel to a pixel, the cache, and the calm looks drawing nothing.

use super::super::{Look, ThemeChoice, apply};
use super::pixels::{px, snap, snap_rect, texels, tile, whole};
use super::{cache, strongest};
use egui::epaint::{Mesh, RectShape, Shape};
use egui::{Color32, ColorImage, Context, Rect, TextureId, Vec2, pos2, vec2};
use std::cell::Cell;
use std::sync::Arc;

/// The densities of the screens the app runs on: 1x, Windows at 125 and
/// 150 percent, Retina at 2x and 3x. The text size multiplies them.
pub(super) const DENSITIES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];
/// Lengths the drawing asks for, in points: hairlines, offsets, periods.
const ASKED: [f32; 8] = [0.25, 0.5, 1.0, 1.5, 2.0, 7.0, 24.0, 26.5];

pub(super) fn on_pixels(points: f32, ppp: f32) -> bool {
    let p = points * ppp;
    (p - p.round()).abs() < 1e-3
}

#[test]
fn lengths_land_on_whole_pixels_and_no_line_is_thinner_than_one() {
    for ppp in DENSITIES {
        assert!(on_pixels(px(ppp), ppp));
        for pt in ASKED {
            let w = whole(pt, ppp);
            assert!(on_pixels(w, ppp), "{pt} at {ppp}x is {w}");
            assert!(w * ppp >= 1.0 - 1e-3, "{pt} at {ppp}x is under a pixel");
            assert_eq!(texels(pt, ppp) as f32, (w * ppp).round());
            assert!(on_pixels(snap(pt + 0.37, ppp), ppp));
        }
        let r = Rect::from_min_max(pos2(0.3, 10.13), pos2(100.71, 33.3));
        let r = snap_rect(r, ppp);
        for v in [r.min.x, r.min.y, r.max.x, r.max.y] {
            assert!(on_pixels(v, ppp), "{v} at {ppp}x");
        }
        let [w, h] = tile(vec2(24.0, 0.3), ppp);
        assert!(w >= 1 && h >= 1);
    }
}

pub(super) fn frame(ctx: &Context) {
    run(ctx, |_| {});
}

/// A frame of `add`; its textures go nowhere, as no frame is drawn.
pub(super) fn run(ctx: &Context, add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut out = ctx.run_ui(Default::default(), add);
    out.textures_delta.clear();
    out
}

#[test]
fn a_tiled_texture_lies_on_pixels_one_texel_to_a_pixel() {
    let ctx = Context::default();
    for ppp in DENSITIES {
        ctx.set_pixels_per_point(ppp);
        frame(&ctx);
        let texture = (TextureId::User(7), [6, 4]);
        let rect = Rect::from_min_max(pos2(10.3, 20.6), pos2(200.45, 90.2));
        let out = run(&ctx, |ui| {
            let tiled = cache::tile(ui.painter(), rect, texture, pos2(3.3, 7.1), Color32::WHITE);
            ui.painter().add(tiled);
        });
        let tiled: Vec<RectShape> = out
            .shapes
            .into_iter()
            .filter_map(|c| match c.shape {
                Shape::Rect(r) if r.brush.is_some() => Some(r),
                _ => None,
            })
            .collect();
        let [r] = &tiled[..] else {
            panic!("one rectangle, not {}", tiled.len());
        };
        let uv = r.brush.as_ref().expect("textured").uv;
        for v in [r.rect.min.x, r.rect.min.y, r.rect.max.x, r.rect.max.y] {
            assert!(on_pixels(v, ppp), "{v} at {ppp}x");
        }
        let texels_across = uv.width() * 6.0;
        let texels_down = uv.height() * 4.0;
        assert!(
            (texels_across - r.rect.width() * ppp).abs() < 1e-2,
            "{ppp}x"
        );
        assert!((texels_down - r.rect.height() * ppp).abs() < 1e-2, "{ppp}x");
    }
}

#[test]
fn a_texture_is_made_once_per_look_and_density() {
    let ctx = Context::default();
    frame(&ctx);
    let made = Cell::new(0);
    let make = |ppp: f32| {
        made.set(made.get() + 1);
        ColorImage::filled([texels(3.0, ppp), 1], Color32::WHITE)
    };
    let first = cache::texture(&ctx, Look::Dark, "test", make);
    let again = cache::texture(&ctx, Look::Dark, "test", make);
    assert_eq!(first, again);
    assert_eq!(made.get(), 1);
    ctx.set_pixels_per_point(2.0);
    frame(&ctx);
    let denser = cache::texture(&ctx, Look::Dark, "test", make);
    assert_eq!(made.get(), 2, "made again for another density");
    assert_eq!(denser.1, [6, 1], "at its size in pixels there");
    cache::texture(&ctx, Look::Light, "test", make);
    assert_eq!(made.get(), 3, "and for another look");
    // Loaded textures wait for a frame to hand them to the renderer.
    frame(&ctx);
}

#[test]
fn the_calm_looks_draw_nothing_and_so_declare_nothing() {
    for look in [Look::Dark, Look::Light, Look::HighContrast] {
        assert!(!look.draws(), "{look:?}");
    }
    for look in Look::ALL.into_iter().filter(|l| !l.draws()) {
        assert!(strongest(look).is_empty(), "{look:?}");
    }
}

#[test]
fn a_part_of_a_calm_look_adds_no_shapes() {
    let ctx = Context::default();
    for choice in [ThemeChoice::Dark, ThemeChoice::HighContrast] {
        apply(&ctx, choice);
        frame(&ctx);
        let count = |decorated: bool| {
            let out = run(&ctx, |ui| {
                let add = |ui: &mut egui::Ui| {
                    ui.label("garden-planner");
                };
                match decorated {
                    true => super::part(ui, super::Part::Main, egui::Margin::ZERO, add),
                    false => add(ui),
                }
            });
            out.shapes.len()
        };
        assert_eq!(count(true), count(false), "{choice:?}");
    }
}

/// A glow round the control the keyboard is on, or under a filled button,
/// lies wherever that control is, and a menu's glow wherever it opens: on
/// the session bar and the activity strip too. A look that draws them
/// holds text to them over every part.
#[test]
fn a_look_that_glows_declares_its_glows_over_every_part() {
    // A glow is a shadow that sits square under what casts it.
    let glows = |l: &Look| {
        let menu = super::super::visuals::form(*l).menu_shadow;
        menu.offset == [0, 0] && menu.blur > 0
    };
    let looks: Vec<Look> = Look::ALL.into_iter().filter(glows).collect();
    assert!(looks.contains(&Look::FutureNeon) && looks.contains(&Look::GreenScreen));
    for look in looks {
        let names: Vec<_> = strongest(look).into_iter().map(|(n, _)| n).collect();
        for part in [
            "the ground",
            "the surface",
            "the list",
            "the bar",
            "the strip",
        ] {
            assert!(
                names.iter().any(|n| n.ends_with(part)),
                "{look:?} names nothing over {part}: {names:?}"
            );
        }
    }
}

/// The size of the texture chalk dust is drawn with in a list at `ppp`.
fn dust_size(ctx: &Context, ppp: f32) -> [usize; 2] {
    ctx.set_pixels_per_point(ppp);
    frame(ctx);
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let mut id = None;
    run(ctx, |ui| {
        for shape in super::chalk::part(super::Part::List, rect, ui.painter()) {
            if let Shape::Rect(r) = shape {
                id = r.brush.map(|b| b.fill_texture_id);
            }
        }
    });
    let id = id.expect("dust drawn as a texture");
    let meta = ctx.tex_manager().read().meta(id).cloned();
    meta.expect("a texture of its own").resolution
}

#[test]
fn chalk_dust_is_made_once_whatever_the_density_and_stays_small() {
    let ctx = Context::default();
    apply(&ctx, ThemeChoice::Chalkboard);
    let first = dust_size(&ctx, 1.0);
    let made = cache::made(&ctx);
    for ppp in [2.0, 4.0, 1.25, 1.0] {
        let size = dust_size(&ctx, ppp);
        assert!(size[0] <= 256 && size[1] <= 256, "at {ppp}x {size:?}");
        assert_eq!(size, first, "at {ppp}x");
    }
    assert_eq!(cache::made(&ctx), made, "made again for another density");
}

#[test]
fn a_texture_is_kept_for_the_last_two_densities() {
    let ctx = Context::default();
    let made = Cell::new(0);
    let make = |ppp: f32| {
        made.set(made.get() + 1);
        ColorImage::filled([texels(3.0, ppp), 1], Color32::WHITE)
    };
    for ppp in [1.0, 2.0, 1.0, 2.0] {
        ctx.set_pixels_per_point(ppp);
        frame(&ctx);
        cache::texture(&ctx, Look::Dark, "test", make);
    }
    assert_eq!(
        made.get(),
        2,
        "a window moved back and forth between two screens"
    );
    frame(&ctx);
}

/// A mesh on a pattern holds its texture: a window taken through two
/// other densities and back, as zooming does, finds the mesh made again
/// with the texture, not naming the one let go.
#[test]
fn a_kept_mesh_names_no_texture_let_go() {
    let ctx = Context::default();
    let make = |ppp: f32| ColorImage::filled([texels(3.0, ppp), 1], Color32::WHITE);
    for ppp in [1.0, 2.0, 1.5, 1.0] {
        ctx.set_pixels_per_point(ppp);
        frame(&ctx);
        let (tex, _) = cache::texture(&ctx, Look::Dark, "test", make);
        let mesh = cache::mesh(&ctx, Look::Dark, "test", &[], |_| Mesh::with_texture(tex));
        let live = ctx.tex_manager().read().meta(mesh.texture_id).is_some();
        assert!(live, "at {ppp}x the mesh names a texture let go");
    }
}

#[test]
fn a_mesh_that_stays_put_is_not_copied_again() {
    let ctx = Context::default();
    frame(&ctx);
    let make = |size: Vec2, _| {
        let mut m = Mesh::default();
        m.add_colored_rect(Rect::from_min_size(pos2(0.0, 0.0), size), Color32::RED);
        m
    };
    let mesh = |rect: Rect| match cache::sized(&ctx, Look::Dark, "test", rect, make) {
        Shape::Mesh(m) => m,
        other => panic!("{other:?}"),
    };
    let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 30.0));
    let first = mesh(rect);
    frame(&ctx);
    assert!(
        Arc::ptr_eq(&first, &mesh(rect)),
        "copied for the same place"
    );
    let moved = mesh(rect.translate(vec2(0.0, 7.0)));
    assert_eq!(moved.vertices[0].pos.y, first.vertices[0].pos.y + 7.0);
}

/// A key holds six values: a seventh would be dropped, and two meshes told
/// apart only by it would be taken for one.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "values for a key of six")]
fn a_key_of_more_than_six_values_is_refused() {
    let ctx = Context::default();
    cache::mesh(&ctx, Look::Dark, "test", &[0.0; 7], |_| Mesh::default());
}
