//! What the showy looks draw lies on whole pixels at every density, the
//! window's and a zoomed one's: thin lines, outlines and the edges of
//! patterns, and each crisp pattern one texel to a pixel.

use super::super::apply;
use super::Part;
use super::showy_tests::{PARTS, ZOOMED, drawing, flatten, showy};
use super::tests::{DENSITIES, frame, on_pixels, run};
use crate::model::ThemeChoice;
use egui::epaint::Shape;
use egui::epaint::textures::TextureMeta;
use egui::{Context, Margin, Pos2, Rect, Sense, TextureFilter, pos2, vec2};

/// The sweep below draws every part from `SMALL` points across to `SWEEP`
/// more, a pixel at a time: past where a pattern made in steps repeats,
/// so one cut short at a part's edge comes out thin at one of the sizes.
const SMALL: f32 = 240.0;
const SWEEP: f32 = 80.0;

/// Each way a quad of one colour reaches across, if `q` is one lying
/// square to the pixel grid: its left, right, top and bottom.
fn square(q: [Pos2; 4]) -> Option<[f32; 4]> {
    let xs = q.map(|p| p.x);
    let ys = q.map(|p| p.y);
    let (l, r) = (
        xs.iter().copied().fold(f32::MAX, f32::min),
        xs.iter().copied().fold(f32::MIN, f32::max),
    );
    let (t, b) = (
        ys.iter().copied().fold(f32::MAX, f32::min),
        ys.iter().copied().fold(f32::MIN, f32::max),
    );
    let edge = |v: f32, a: f32, b: f32| (v - a).abs() < 1e-4 || (v - b).abs() < 1e-4;
    let square = xs.iter().all(|x| edge(*x, l, r)) && ys.iter().all(|y| edge(*y, t, b));
    square.then_some([l, r, t, b])
}

/// Where a thin line or a pattern in `shape` falls off the pixel grid or
/// under a pixel wide.
fn off_grid(ctx: &Context, shape: &Shape, ppp: f32) -> Vec<String> {
    let mut bad = Vec::new();
    let mut thin = |what: &str, a: f32, b: f32| {
        let across = (b - a) * ppp;
        if across < 3.0 - 1e-3 && !(on_pixels(a, ppp) && on_pixels(b, ppp) && across >= 1.0 - 1e-3)
        {
            bad.push(format!("{what} from {a} to {b}"));
        }
    };
    match shape {
        Shape::Rect(r) => {
            if let Some(brush) = &r.brush {
                let meta = ctx
                    .tex_manager()
                    .read()
                    .meta(brush.fill_texture_id)
                    .cloned();
                for v in [r.rect.min.x, r.rect.min.y, r.rect.max.x, r.rect.max.y] {
                    if !on_pixels(v, ppp) {
                        bad.push(format!("a pattern's edge at {v}"));
                    }
                }
                // egui draws a rectangle two pixels thin or less as a line
                // of its fill, dropping the pattern it is given.
                if r.rect.size().min_elem() * ppp <= 2.0 + 1e-3 {
                    bad.push(format!(
                        "a pattern {} points thin",
                        r.rect.size().min_elem()
                    ));
                }
                // A soft pattern is smoothed, a texel a point at every density.
                if let Some(TextureMeta {
                    resolution: [w, h],
                    options,
                    ..
                }) = meta
                {
                    let soft = options.magnification == TextureFilter::Linear;
                    let per = if soft { 1.0 } else { ppp };
                    let across = brush.uv.width() * w as f32 - r.rect.width() * per;
                    let down = brush.uv.height() * h as f32 - r.rect.height() * per;
                    if across.abs() > 1e-2 || down.abs() > 1e-2 {
                        bad.push("a pattern not a texel to a pixel, nor to a point".into());
                    }
                }
            }
            bad.extend(smeared("an outline", r.stroke.width, ppp));
        }
        Shape::Mesh(m) => {
            let tris: Vec<&[u32]> = m.indices.chunks(3).collect();
            let mut k = 0;
            while k + 1 < tris.len() {
                let (a, b) = (tris[k], tris[k + 1]);
                let i = a[0];
                let quad = a == [i, i + 1, i + 2] && b == [i, i + 2, i + 3];
                if !quad {
                    k += 1;
                    continue;
                }
                k += 2;
                let v = |n: u32| &m.vertices[n as usize];
                let colours = [i, i + 1, i + 2, i + 3].map(|n| v(n).color);
                // A soft edge or a gradient fades on purpose.
                if colours.iter().any(|c| *c != colours[0]) || colours[0].a() == 0 {
                    continue;
                }
                if let Some([l, r, t, b]) = square([i, i + 1, i + 2, i + 3].map(|n| v(n).pos)) {
                    thin("a line across", t, b);
                    thin("a line down", l, r);
                }
            }
        }
        Shape::LineSegment { stroke, .. } => bad.extend(smeared("a line", stroke.width, ppp)),
        Shape::Path(p) => bad.extend(smeared("a path", p.stroke.width, ppp)),
        Shape::Circle(c) => bad.extend(smeared("a circle's edge", c.stroke.width, ppp)),
        _ => {}
    }
    bad
}

/// A line `width` points wide that is not a whole number of pixels, one at
/// least, is smeared across the pixels on either side of it.
fn smeared(what: &str, width: f32, ppp: f32) -> Option<String> {
    let w = width * ppp;
    let off = width > 0.0 && ((w - w.round()).abs() > 1e-3 || w < 1.0 - 1e-3);
    off.then(|| format!("{what} {width} points wide"))
}

#[test]
fn what_the_looks_draw_lies_on_whole_pixels_at_every_density() {
    let ctx = Context::default();
    // A part whose edges lie off the pixel grid, as a panel's can.
    let rect = Rect::from_min_max(pos2(20.3, 41.7), pos2(611.1, 433.45));
    let mut bad = Vec::new();
    for choice in showy() {
        apply(&ctx, choice);
        for ppp in DENSITIES.into_iter().chain(ZOOMED) {
            ctx.set_pixels_per_point(ppp);
            frame(&ctx);
            for part in PARTS {
                for shape in drawing(&ctx, part, rect) {
                    for b in off_grid(&ctx, &shape, ppp) {
                        bad.push(format!("{choice:?}, {part:?} at {ppp}x: {b}"));
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} off the grid:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn no_pattern_is_cut_thin_at_any_size() {
    let ctx = Context::default();
    let mut bad = Vec::new();
    for choice in showy() {
        apply(&ctx, choice);
        for ppp in [1.0, 2.0] {
            ctx.set_pixels_per_point(ppp);
            frame(&ctx);
            for k in 0..=(SWEEP * ppp) as usize {
                let side = SMALL + k as f32 / ppp;
                let rect = Rect::from_min_size(pos2(20.3, 41.7), vec2(side, side));
                for part in PARTS {
                    for shape in drawing(&ctx, part, rect) {
                        for b in off_grid(&ctx, &shape, ppp) {
                            bad.push(format!("{choice:?}, {part:?} {side} across at {ppp}x: {b}"));
                        }
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} off the grid, the first:\n{}",
        bad.len(),
        bad[..bad.len().min(30)].join("\n")
    );
}

/// Settings' theme picker, each theme chosen in turn at every density:
/// every card, what it hints at of its theme's drawing and the chosen
/// one's outline and check lie on whole pixels too.
#[test]
fn every_card_in_the_picker_lies_on_whole_pixels_at_every_density() {
    let ctx = Context::default();
    let room = Rect::from_min_size(pos2(20.3, 41.7), vec2(560.0, 900.0));
    let mut bad = Vec::new();
    for choice in ThemeChoice::ALL {
        apply(&ctx, choice);
        for ppp in DENSITIES.into_iter().chain(ZOOMED) {
            ctx.set_pixels_per_point(ppp);
            frame(&ctx);
            let out = run(&ctx, |ui| {
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
                crate::ui::theme_picker::show(&mut ui, choice);
            });
            let mut shapes = Vec::new();
            for clipped in out.shapes {
                flatten(clipped.shape, &mut shapes);
            }
            for shape in shapes {
                for b in off_grid(&ctx, &shape, ppp) {
                    bad.push(format!("{choice:?} chosen at {ppp}x: {b}"));
                }
            }
        }
    }
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} off the grid:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// A sheet wider than a texture may be goes in pieces, none of them a
/// sliver: at 4x, sheets a few pixels past two and three textures wide.
#[test]
fn a_sheet_in_pieces_has_no_piece_thin() {
    let ctx = Context::default();
    apply(&ctx, ThemeChoice::Cartoon);
    ctx.set_pixels_per_point(4.0);
    frame(&ctx);
    let most = ctx.input(|i| i.max_texture_side) as f32;
    let mut bad = Vec::new();
    for pieces in [2.0, 3.0] {
        for past in 0..8 {
            let width = (most * pieces + past as f32) / 4.0;
            let wide = Rect::from_min_size(pos2(10.0, 10.0), vec2(width, 300.0));
            let out = run(&ctx, |ui| {
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(wide));
                super::part(&mut ui, Part::Sheet, Margin::ZERO, |ui| {
                    let title = ui.allocate_response(vec2(width, 26.0), Sense::hover());
                    super::title(ui, title.rect);
                });
            });
            let mut shapes = Vec::new();
            for clipped in out.shapes {
                flatten(clipped.shape, &mut shapes);
            }
            for shape in shapes {
                let found = off_grid(&ctx, &shape, 4.0);
                bad.extend(found.into_iter().map(|b| format!("{width} across: {b}")));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
