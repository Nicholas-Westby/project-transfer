//! Drag on bare board to leave chalk, ink, or a string of bubbles.
//! This observes pointer input without registering a drag target. It
//! never claims a click, changes focus or requests an animation frame.
use super::{Look, Slot, brush, bubbles, look, this_frame};
use crate::model::ProjectId;
use egui::epaint::Mesh;
use egui::{Color32, Context, Painter, Popup, Pos2, Rect, Shape, vec2};
use std::collections::VecDeque;
use std::sync::Arc;

/// Retain a few thousand points. Appending to the last mesh never
/// requires copying all the earlier strokes that egui is still drawing.
const CHUNKS: usize = 24;
const VERTICES: usize = 1024;

#[derive(Default)]
pub(crate) struct Boards {
    showing: Option<(Look, Option<ProjectId>)>,
    surfaces: [Surface; 2],
}

#[derive(Default)]
struct Surface {
    last: Option<Pos2>,
    area: Option<Rect>,
    obstacles: Vec<Rect>,
    ink: VecDeque<Arc<Mesh>>,
}

impl Boards {
    pub(crate) fn paint(&mut self, ctx: &Context, project: Option<ProjectId>) {
        let style = look(ctx);
        if !matches!(style, Look::Chalkboard | Look::Whiteboard | Look::Bubbles) {
            if self.showing.is_some() {
                *self = Self::default();
            }
            return;
        }
        let showing = Some((style, project));
        if showing != self.showing {
            self.surfaces = Default::default();
            self.showing = showing;
        }
        let (pos, start, down, erase, shift) = ctx.input(|i| {
            let p = &i.pointer;
            (
                p.interact_pos(),
                p.primary_pressed(),
                p.primary_down(),
                p.secondary_pressed(),
                i.modifiers.shift,
            )
        });
        if !start
            && !erase
            && self
                .surfaces
                .iter()
                .all(|s| s.last.is_none() && s.ink.is_empty())
        {
            return;
        }
        let (slots, blocked) = this_frame(ctx, |f| (f.boards, f.sheet || !f.menus.is_empty()));
        let free = !blocked && !Popup::is_any_open(ctx) && ctx.dragged_id().is_none();
        for (s, slot) in self.surfaces.iter_mut().zip(slots) {
            let Some(slot) = slot else {
                *s = Surface::default();
                continue;
            };
            let area = slot.clip.shrink(6.);
            let here = pos
                .filter(|&at| free && area.contains(at) && ctx.layer_id_at(at) == Some(slot.layer));
            if here.is_none() {
                s.last = None;
            }
            if s.ink.is_empty() && s.last.is_none() && !(start && here.is_some()) {
                continue;
            }
            // If a scroll, resize, or new row could place ink beneath
            // text, wipe this panel before showing the changed layout.
            let obstacles = obstacles(ctx, slot, area);
            if Some(area) != s.area || obstacles != s.obstacles {
                s.area = Some(area);
                s.ink.clear();
                s.last = None;
                s.obstacles = obstacles;
            }
            let painter = Painter::new(ctx.clone(), slot.layer, area);
            if let Some(at) = here {
                let padding = if style == Look::Bubbles { 11. } else { 4. };
                let clear = |from| {
                    let stroke = Rect::from_two_pos(from, at).expand(padding);
                    !s.obstacles.iter().any(|r| r.intersects(stroke))
                };
                if erase && clear(at) {
                    s.ink.clear();
                    s.last = None;
                } else if start {
                    s.last = clear(at).then_some(at);
                } else if let Some(from) = s.last {
                    if !clear(from) {
                        s.last = None;
                    } else if from.distance(at) >= if style == Look::Bubbles { 12. } else { 1.2 } {
                        s.stroke(&painter, style, from, at, shift);
                        s.last = Some(at);
                    }
                }
            }
            if !down {
                s.last = None;
            }
            if !s.ink.is_empty() {
                painter.set(
                    slot.at,
                    Shape::Vec(s.ink.iter().cloned().map(Shape::Mesh).collect()),
                );
            }
        }
    }
}

/// Keep clear of disabled controls too, and text that takes no pointer
/// input. Layout containers often fill a whole panel and are transparent.
fn obstacles(ctx: &Context, slot: Slot, area: Rect) -> Vec<Rect> {
    let mut rects = Vec::new();
    ctx.viewport(|v| {
        for w in v.this_pass.widgets.get_layer(slot.layer) {
            if w.visible && w.sense.interactive() && area.intersects(w.interact_rect) {
                rects.push(w.interact_rect);
            }
        }
    });
    ctx.graphics(|g| {
        if let Some(list) = g.get(slot.layer) {
            for entry in list.all_entries() {
                if let Shape::Text(t) = &entry.shape {
                    let rect = t.visual_bounding_rect().intersect(entry.clip_rect);
                    if area.intersects(rect) {
                        rects.push(rect);
                    }
                }
            }
        }
    });
    rects
}

impl Surface {
    fn stroke(&mut self, painter: &Painter, style: Look, from: Pos2, to: Pos2, shift: bool) {
        let distance = to.distance(from);
        let bubbles = style == Look::Bubbles;
        let spacing = if bubbles { 14. } else { 4. };
        let count = (distance / spacing).ceil().clamp(1., 256.) as u32;
        let mut a = from;
        for i in 1..=count {
            if self.ink.back().is_none_or(|m| m.vertices.len() >= VERTICES) {
                if self.ink.len() == CHUNKS {
                    self.ink.pop_front();
                }
                let mesh = if bubbles {
                    Mesh::with_texture(bubbles::texture(painter))
                } else {
                    Mesh::default()
                };
                self.ink.push_back(Arc::new(mesh));
            }
            let mesh = Arc::make_mut(self.ink.back_mut().unwrap());
            let b = from.lerp(to, i as f32 / count as f32);
            let seed = (b.x.to_bits() as u64) << 32 | b.y.to_bits() as u64;
            let grain = brush::hash(seed);
            let ppp = painter.pixels_per_point();
            match style {
                Look::Bubbles => {
                    let tint = if shift {
                        Color32::LIGHT_RED
                    } else {
                        Color32::WHITE
                    };
                    bubbles::bubble(mesh, b, 3. + 7. * grain, tint);
                }
                Look::Whiteboard => {
                    let c = if shift {
                        Color32::from_rgb(4, 145, 136)
                    } else {
                        Color32::from_rgb(77, 64, 188)
                    };
                    brush::line(mesh, (a, b), 2.1, (c, c), ppp);
                }
                _ => {
                    let chalk = if shift {
                        Color32::from_rgb(255, 222, 117)
                    } else {
                        Color32::from_rgb(250, 248, 229)
                    };
                    let c = chalk.gamma_multiply(0.46 + grain * 0.32);
                    brush::line(mesh, (a, b), 1.6 + grain, (c, c), ppp);
                    let dust = b + vec2(brush::hash(seed ^ 1) - 0.5, grain - 0.5) * 5.;
                    mesh.add_colored_rect(Rect::from_center_size(dust, vec2(1., 1.)), c);
                }
            }
            a = b;
        }
    }
}
