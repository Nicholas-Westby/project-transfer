//! Where the last frame's drawing has an edge that shows: the lines of
//! frames, the ends of fills, text, lines and marks.

use egui::epaint::{ClippedShape, RectShape, TextShape};
use egui::{Color32, Pos2, Rect, Shape, StrokeKind, Vec2};

/// Something drawn that no other control's box may touch.
#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: &'static str,
    pub what: String,
    /// The part of it that shows, such as one side of a frame.
    pub at: Rect,
    /// All of it.
    pub whole: Rect,
    order: usize,
}

/// What a frame drew.
#[derive(Default)]
pub struct Drawn {
    pub things: Vec<Thing>,
    /// Fills that hide what was drawn before them.
    covers: Vec<(Rect, Color32, usize)>,
    order: usize,
}

impl Drawn {
    /// `plain` for a look that draws nothing of its own: one that does puts
    /// its drawing, which lies behind everything, in shapes of many.
    pub fn of(shapes: &[ClippedShape], plain: bool) -> Drawn {
        let mut drawn = Drawn::default();
        for s in shapes {
            drawn.add(&s.shape, s.clip_rect, plain);
        }
        drawn
    }

    fn add(&mut self, shape: &Shape, clip: Rect, plain: bool) {
        self.order += 1;
        match shape {
            // A sheet or a menu, whose shadow is no edge.
            Shape::Vec(two)
                if let [Shape::Rect(_), Shape::Rect(frame)] = &two[..]
                    && frame.fill.a() == 255 =>
            {
                self.rect(frame, clip)
            }
            Shape::Vec(_) if !plain => {}
            Shape::Vec(all) => all.iter().for_each(|s| self.add(s, clip, plain)),
            Shape::Rect(r) => self.rect(r, clip),
            Shape::Text(t) => self.text(t, clip),
            Shape::LineSegment { points, stroke } if stroke.color.a() > 0 => {
                let at = Rect::from_two_pos(points[0], points[1]).expand(stroke.width / 2.0);
                self.thing("line", String::new(), at, at, clip);
            }
            Shape::Circle(c) if c.fill.a() > 0 || c.stroke.width > 0.0 => {
                let at = Rect::from_center_size(c.center, Vec2::splat(2.0 * c.radius));
                self.thing("mark", String::new(), at, at, clip);
            }
            Shape::Path(p) => {
                let at = p.visual_bounding_rect();
                if at.is_finite() && at.is_positive() {
                    self.thing("mark", String::new(), at, at, clip);
                }
            }
            _ => {}
        }
    }

    fn thing(&mut self, kind: &'static str, what: String, at: Rect, whole: Rect, clip: Rect) {
        let at = at.intersect(clip);
        if at.width() >= 0.0 && at.height() >= 0.0 {
            let order = self.order;
            let thing = Thing {
                kind,
                what,
                at,
                whole,
                order,
            };
            self.things.push(thing);
        }
    }

    /// The four sides of a frame that shows: a line's width, or none for
    /// the edge of a fill that differs from what is under it.
    fn rect(&mut self, r: &RectShape, clip: Rect) {
        // A shadow or a glow has no edge.
        if r.blur_width > 0.0 || r.brush.is_some() {
            return;
        }
        let line = if r.stroke.color.a() > 0 {
            r.stroke.width
        } else {
            0.0
        };
        let outer = match r.stroke_kind {
            StrokeKind::Inside => r.rect,
            StrokeKind::Middle => r.rect.expand(line / 2.0),
            StrokeKind::Outside => r.rect.expand(line),
        };
        let under = self
            .covers
            .iter()
            .rev()
            .find(|c| c.0.contains(r.rect.center()));
        let shows = r.fill.a() > 0 && under.is_none_or(|c| c.1 != r.fill);
        if line > 0.0 || shows {
            let kind = if line > 0.0 { "frame" } else { "fill" };
            let inner = outer.shrink(line);
            for side in [
                Rect::from_min_max(outer.min, Pos2::new(inner.left(), outer.bottom())),
                Rect::from_min_max(Pos2::new(inner.right(), outer.top()), outer.max),
                Rect::from_min_max(outer.min, Pos2::new(outer.right(), inner.top())),
                Rect::from_min_max(Pos2::new(outer.left(), inner.bottom()), outer.max),
            ] {
                self.thing(kind, String::new(), side, outer, clip);
            }
        }
        if r.fill.a() == 255 {
            self.covers
                .push((r.rect.intersect(clip), r.fill, self.order));
        }
    }

    fn text(&mut self, t: &TextShape, clip: Rect) {
        for row in &t.galley.rows {
            let bounds = row.visuals.mesh_bounds;
            if !bounds.is_finite() || !bounds.is_positive() {
                continue;
            }
            // As high as a line of its font, whatever its letters.
            let across = bounds.translate(row.pos.to_vec2() + t.pos.to_vec2());
            let down = row.rect().translate(t.pos.to_vec2());
            let at = Rect::from_x_y_ranges(across.x_range(), down.y_range());
            self.thing("text", row.text(), at, at, clip);
        }
    }

    /// Whether something drawn later hides the part of `t` that is in `near`.
    pub fn hidden(&self, t: &Thing, near: Rect) -> bool {
        let part = t.at.intersect(near);
        self.covers
            .iter()
            .any(|(at, _, order)| *order > t.order && at.contains_rect(part))
    }
}
