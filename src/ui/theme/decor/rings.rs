//! Round the control the keyboard is on, in a look that draws more there than
//! the control does itself: a glow under it, or a heavy ring on top.

use super::super::{Look, Palette, look, visuals};
use super::hooks::Around;
use super::{cartoon, neon, phosphor, pixels};
use egui::{Context, CornerRadius, Rect, Shape, Stroke, StrokeKind, pos2};

/// What `look` draws round the control the keyboard is on at `rect`: a
/// glow under it and a ring on top.
pub(super) fn around(ctx: &Context, look: Look, rect: Rect) -> Around {
    let p = Palette::look(look);
    let radius = visuals::form(look).radius;
    match look {
        Look::FutureNeon => (neon::focus(rect, radius), Vec::new()),
        Look::GreenScreen => (phosphor::focus(rect, radius, p), Vec::new()),
        Look::Cartoon => (Vec::new(), heavy(ctx, rect, radius, p)),
        _ => Around::default(),
    }
}

/// The control's outline made heavier, and a second ring in the accent
/// outside it, which stands 3:1 from every fill it can lie on.
fn heavy(ctx: &Context, rect: Rect, radius: u8, p: &Palette) -> Vec<Shape> {
    let ppp = ctx.pixels_per_point();
    let (w, gap, over) = lines(ppp);
    let r = pixels::snap_rect(rect, ppp).shrink(over);
    let ring = r.expand(w + gap);
    let outer = CornerRadius::same(radius.saturating_add((w + gap).round() as u8));
    let inner = CornerRadius::same(radius);
    vec![
        Shape::rect_stroke(r, inner, Stroke::new(w, p.ink), StrokeKind::Outside),
        Shape::rect_stroke(ring, outer, Stroke::new(w, p.route), StrokeKind::Outside),
    ]
}

/// How far outside the control `heavy` may reach: controls stand 6 apart.
const REACH: f32 = 5.0;

/// How wide each line of `heavy` is and the gap between them, in whole
/// pixels, and how far over the control's own outline it starts, where they
/// come out wider than `REACH`.
fn lines(ppp: f32) -> (f32, f32, f32) {
    let (w, gap) = (cartoon::heavy(ppp), pixels::whole(1.0, ppp));
    let more = (2.0 * w + gap - REACH) * ppp;
    (w, gap, (more - 0.01).ceil().max(0.0) / ppp)
}

/// How far outside the control the keyboard is on `look` draws its ring at
/// `ppp` pixels per point. One that glows there instead draws no edge.
pub fn ring_reach(look: Look, ppp: f32) -> f32 {
    match look {
        Look::Cartoon => {
            let (w, gap, over) = lines(ppp);
            2.0 * w + gap - over
        }
        _ => 0.0,
    }
}

/// How far past the box of a control without a frame, such as a link, its
/// ring may reach.
pub const PAST_BOX: f32 = 1.0;

/// `PAST_BOX` in a look that rings controls itself, and nothing in others.
pub fn past_box(ctx: &Context) -> f32 {
    match ring_reach(look(ctx), ctx.pixels_per_point()) > 0.0 {
        true => PAST_BOX,
        false => 0.0,
    }
}

/// What a ring goes round for a control that lights up in a box at `at`: a
/// heavy ring takes the place of the box's edge, or it would reach what
/// stands beside the control.
pub(super) fn within(ctx: &Context, look: Look, at: Rect) -> Rect {
    let reach = ring_reach(look, ctx.pixels_per_point());
    at.shrink((reach - PAST_BOX).max(0.0))
}

/// How far a ring or glow round the focused control reaches outside it.
const AROUND: f32 = 24.0;

/// Where a ring round a control at `rect`, of which `seen` is in sight, may
/// show: round the sides in sight, and not past a side its scroll area
/// cuts off.
pub(super) fn seen(rect: Rect, seen: Rect) -> Rect {
    let reach = |cut: bool| if cut { 0.0 } else { AROUND };
    Rect::from_min_max(
        pos2(
            seen.left() - reach(seen.left() > rect.left()),
            seen.top() - reach(seen.top() > rect.top()),
        ),
        pos2(
            seen.right() + reach(seen.right() < rect.right()),
            seen.bottom() + reach(seen.bottom() < rect.bottom()),
        ),
    )
}
