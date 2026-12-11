//! Cartoon: flat bright fills, one to each part of the window, held in
//! heavy black lines. A black line along the foot of the yellow session
//! bar, broken by a zigzag notch where the cream ground pushes up into the
//! bar beside the project list; black edges down the blue list, along the
//! top of the mint activity strip and round the project view; a pink band
//! behind a sheet's title with a scalloped edge; a lavender band behind
//! section headings; the shown project a white pill in a black outline;
//! round the control the keyboard is on, a heavier outline and a second
//! ring in the accent. The fills themselves are the palette's.
//!
//! Nothing here lies behind text but the palette's own fills, which the
//! contrast test holds as fills; the lines go round what they mark, and
//! the notch and the scallops hang in room kept for them, under no text
//! and over no control.

use super::brush::{corners, quad, tessellated};
use super::{Part, cache, pixels, scallops};
use crate::ui::marks;
use crate::ui::theme::{Look, Palette, visuals};
use egui::epaint::Mesh;
use egui::{
    Color32, Context, CornerRadius, Painter, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

/// The room the session bar keeps for its foot, in points.
pub const BAR_ROOM: i8 = 10;
/// Room kept under a sheet's title for the scallops that hang from its band.
pub const TITLE_ROOM: f32 = 6.0;
/// How wide the heavy lines are, in points; drawn in whole pixels.
const HEAVY: f32 = 2.0;
/// The notch: how many teeth, how wide each, and how far past the list's
/// edge it starts.
const TEETH: usize = 3;
const TOOTH: f32 = 16.0;
const NOTCH_IN: f32 = 40.0;
/// About how wide a scallop is, and how far below a title the band ends.
const SCALLOP: f32 = 30.0;
const BAND_UNDER: f32 = 3.0;

fn heavy(ppp: f32) -> f32 {
    pixels::whole(HEAVY, ppp)
}

/// What the look draws for `part`, filling `rect`; `title` is where a
/// sheet's title is.
pub fn part(
    part: Part,
    rect: Rect,
    painter: &Painter,
    p: &Palette,
    title: Option<Rect>,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let edge = |name, along: bool| {
        cache::placed(ctx, Look::Cartoon, name, rect, |r, ppp| {
            let w = heavy(ppp);
            let r = pixels::snap_rect(r, ppp);
            let line = match along {
                true => Rect::from_min_max(r.min, pos2(r.right(), r.top() + w)),
                false => Rect::from_min_max(pos2(r.right() - w, r.top()), r.max),
            };
            let mut mesh = Mesh::default();
            quad(&mut mesh, corners(line), [p.ink; 4]);
            mesh
        })
    };
    match part {
        // Drawn once the list beside it is laid out (`foot`).
        Part::Bar => Vec::new(),
        Part::List => vec![edge("list edge", false)],
        Part::Strip => vec![edge("strip edge", true)],
        Part::Main => {
            let ppp = ctx.pixels_per_point();
            let radius = CornerRadius::same(visuals::form(Look::Cartoon).sheet_radius);
            let stroke = Stroke::new(heavy(ppp), p.ink);
            let r = pixels::snap_rect(rect, ppp);
            vec![Shape::rect_stroke(r, radius, stroke, StrokeKind::Inside)]
        }
        Part::Sheet => match (title, p.band) {
            (Some(t), Some(band)) => {
                title_band(painter, rect, t.bottom() + BAND_UNDER, band.fill, p)
            }
            _ => Vec::new(),
        },
    }
}

/// A band from the top of a sheet at `rect` down to `bottom`, its top
/// corners following the sheet's, with a row of scallops hanging from it
/// outlined in the ink.
fn title_band(
    painter: &Painter,
    rect: Rect,
    bottom: f32,
    fill: Color32,
    p: &Palette,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let form = visuals::form(Look::Cartoon);
    let r = pixels::snap_rect(rect, ppp);
    let bottom = pixels::snap(bottom, ppp);
    let corner = (f32::from(form.sheet_radius) - visuals::edge(&form, ppp)).max(0.0) as u8;
    let top = CornerRadius {
        nw: corner,
        ne: corner,
        sw: 0,
        se: 0,
    };
    let band = Rect::from_min_max(r.min, pos2(r.right(), bottom));
    let row = scallops::Row {
        width: pixels::texels(r.width(), ppp),
        n: (r.width() / SCALLOP).round().max(1.0) as usize,
        ppp,
        w: heavy(ppp) * ppp,
        fill,
        ink: p.ink,
    };
    let at = pos2(r.left(), bottom - scallops::above(row.w) / ppp);
    let mut shapes = vec![Shape::rect_filled(band, top, fill)];
    // A sheet at a high density is wider than a texture may be: it goes in
    // pieces of one width, as egui draws a sliver of one as a line.
    let most = ctx.input(|i| i.max_texture_side).max(1);
    let wide = row.width.div_ceil(row.width.div_ceil(most).max(1)).max(1);
    for from in (0..row.width).step_by(wide) {
        let xs = from..(from + wide).min(row.width);
        let what = [row.width as f32, from as f32];
        let tex = cache::sized_texture(ctx, Look::Cartoon, "scallops", &what, |_| row.image(xs));
        let min = at + vec2(from as f32 / ppp, 0.0);
        let size = vec2(tex.1[0] as f32, tex.1[1] as f32) / ppp;
        shapes.push(cache::tile(
            painter,
            Rect::from_min_size(min, size),
            tex,
            min,
            Color32::WHITE,
        ));
    }
    shapes
}

/// The foot of the session bar at `bar`: a heavy line along its bottom,
/// broken by a notch of teeth where the ground pushes up into the bar's
/// room, a little way past the project list's edge.
pub fn foot(ctx: &Context, bar: Rect, list: Option<Rect>, p: &Palette) -> Vec<Shape> {
    let from = list.map_or(bar.left() + 240.0, |l| l.right()) + NOTCH_IN;
    let key = [bar.min.x, bar.min.y, bar.max.x, bar.max.y, from];
    let made = cache::mesh(ctx, Look::Cartoon, "bar foot", &key, |ppp| {
        notched(bar, from, p, ppp)
    });
    vec![Shape::Mesh(made)]
}

fn notched(bar: Rect, from: f32, p: &Palette, ppp: f32) -> Mesh {
    let w = heavy(ppp);
    let foot = pixels::snap(bar.bottom(), ppp);
    let from = pixels::snap(from, ppp);
    let to = from + pixels::whole(TOOTH * TEETH as f32, ppp);
    // Each tooth a triangle of ground rising into the bar, outlined in the
    // ink by a larger triangle under it.
    let deep = f32::from(BAR_ROOM) - 1.0;
    let tooth = (to - from) / TEETH as f32;
    let mut shapes = Vec::new();
    for i in 0..TEETH {
        let x = from + tooth * i as f32;
        let tip = x + tooth / 2.0;
        let outline = vec![
            pos2(x - w * 0.6, foot),
            pos2(tip, foot - deep),
            pos2(x + tooth + w * 0.6, foot),
        ];
        let ground = vec![
            pos2(x, foot),
            pos2(tip, foot - deep + w * 1.6),
            pos2(x + tooth, foot),
        ];
        shapes.push(Shape::convex_polygon(outline, p.ink, Stroke::NONE));
        shapes.push(Shape::convex_polygon(ground, p.ground, Stroke::NONE));
    }
    let mut mesh = tessellated(shapes, ppp);
    for (a, b) in [(bar.left(), from), (to, bar.right())] {
        let line = Rect::from_min_max(pos2(a, foot - w), pos2(b, foot));
        quad(&mut mesh, corners(line), [p.ink; 4]);
    }
    mesh
}

/// Round the shown project's row at `rect`: the pill's black outline, and
/// the row's marker again just inside it, where the outline leaves it room.
pub fn shown_row(ctx: &Context, rect: Rect, radius: u8, p: &Palette) -> Vec<Shape> {
    let ppp = ctx.pixels_per_point();
    let w = heavy(ppp);
    let r = pixels::snap_rect(rect, ppp);
    let marker = marks::bar_rect(r).translate(vec2(w, 0.0));
    vec![
        Shape::rect_stroke(
            r,
            CornerRadius::same(radius),
            Stroke::new(w, p.ink),
            StrokeKind::Inside,
        ),
        Shape::rect_filled(
            pixels::snap_rect(marker, ppp),
            CornerRadius::same(1),
            p.route,
        ),
    ]
}

/// Under a section heading whose text is at `rect`: a lavender band as
/// wide as the room the heading is in, in a black outline. It ends where
/// that room does, as a scroll bar may lie past it, and in a row with
/// controls after the heading it is tall enough to hold them.
pub fn heading(ui: &Ui, rect: Rect, p: &Palette) -> Vec<Shape> {
    let Some(band) = p.header else {
        return Vec::new();
    };
    let ppp = ui.ctx().pixels_per_point();
    let room = ui.max_rect();
    let half = if ui.layout().is_horizontal() {
        rect.height().max(ui.spacing().interact_size.y) / 2.0 + 4.0
    } else {
        rect.height() / 2.0 + 3.0
    };
    let mid = rect.center().y;
    let r = Rect::from_min_max(
        pos2(room.left() - 8.0, mid - half),
        pos2(room.right(), mid + half),
    );
    let r = pixels::snap_rect(r, ppp);
    let radius = CornerRadius::same(visuals::form(Look::Cartoon).radius);
    let stroke = Stroke::new(heavy(ppp), p.ink);
    vec![
        Shape::rect_filled(r, radius, band.fill),
        Shape::rect_stroke(r, radius, stroke, StrokeKind::Inside),
    ]
}

/// Round the control the keyboard is on: its outline made heavier, and a
/// second ring in the accent outside it, which stands 3:1 from every fill
/// it can lie on.
pub fn focus(ctx: &Context, rect: Rect, radius: u8, p: &Palette) -> Vec<Shape> {
    let ppp = ctx.pixels_per_point();
    let w = heavy(ppp);
    let r = pixels::snap_rect(rect, ppp);
    let gap = pixels::whole(1.0, ppp);
    let ring = r.expand(w + gap);
    let outer = CornerRadius::same(radius.saturating_add((w + gap).round() as u8));
    let inner = CornerRadius::same(radius);
    vec![
        Shape::rect_stroke(r, inner, Stroke::new(w, p.ink), StrokeKind::Outside),
        Shape::rect_stroke(ring, outer, Stroke::new(w, p.route), StrokeKind::Outside),
    ]
}

/// The bar with its notch, and the list, on the theme's card.
pub fn card(painter: &Painter, rect: Rect, p: &Palette) {
    let ink = Stroke::new(pixels::whole(1.5, painter.pixels_per_point()), p.ink);
    let bar = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 9.0));
    let top = CornerRadius {
        nw: 6,
        ne: 6,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(bar, top, p.bar());
    let list = Rect::from_min_max(
        pos2(rect.left(), bar.bottom()),
        pos2(rect.left() + 10.0, rect.bottom()),
    );
    let foot = CornerRadius {
        nw: 0,
        ne: 0,
        sw: 6,
        se: 0,
    };
    painter.rect_filled(list, foot, p.list);
    painter.line_segment([bar.left_bottom(), bar.right_bottom()], ink);
    painter.line_segment([list.right_top(), list.right_bottom()], ink);
    let x = rect.center().x + 6.0;
    let notch = [
        bar.left_bottom() + vec2(x - rect.left(), 0.0),
        pos2(x + 4.0, bar.bottom() - 4.0),
        pos2(x + 8.0, bar.bottom()),
    ];
    painter.add(Shape::convex_polygon(
        notch.to_vec(),
        p.ground,
        Stroke::NONE,
    ));
    painter.line_segment([notch[0], notch[1]], ink);
    painter.line_segment([notch[1], notch[2]], ink);
}

/// Nothing is drawn behind text beyond the palette's own fills, which the
/// contrast test holds as fills.
pub fn strongest() -> Vec<(&'static str, Color32)> {
    Vec::new()
}
