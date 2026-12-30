//! Dragging a project up or down its part of the list. Its row lifts out
//! and follows the pointer, and the other rows of its group part to leave a
//! gap where it would land. Letting go there puts the list in manual order;
//! Escape puts it back.

use super::App;
use super::changes_words::{Mark, mark};
use super::theme::{self, Palette};
use crate::core::UiState;
use crate::model::ProjectId;
use egui::style::ScrollAnimation;
use egui::{
    CursorIcon, Id, Key, LayerId, Order, Rect, Response, RichText, Stroke, StrokeKind, TextStyle,
    TextWrapMode, Ui, Vec2, WidgetText, pos2,
};

/// The project being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub id: ProjectId,
    /// Its row's widget, which egui knows the drag by.
    widget: Id,
    /// Its row where it was picked up, for the size and sides of its copy
    /// and the step between rows.
    row: Rect,
    /// How far below the row's top the pointer took hold of it, so the copy
    /// stays under the same spot of the pointer.
    grab: f32,
    /// Where it lands if let go: a place among the other rows, 0 before
    /// the first.
    place: usize,
    /// When it was picked up. Each drag's gaps start from its own rows,
    /// not from where the last drag left them.
    started: f64,
}

impl Drag {
    /// The step from one row's top to the next one's.
    fn pitch(&self, ui: &Ui) -> f32 {
        self.row.height() + ui.spacing().item_spacing.y
    }
}

/// How near the list's top or bottom edge the pointer scrolls it, and how
/// fast right at the edge, in points per second.
const EDGE: f32 = 28.0;
const SCROLL_SPEED: f32 = 600.0;
/// How long the rows take to part, in seconds.
const PART_TIME: f32 = 0.12;

impl App {
    /// Before the list is drawn: once a drag ends, the order letting go
    /// asks for. Escape, or the project going away, puts it back instead.
    pub(super) fn settle_drag(&mut self, ui: &Ui, s: &UiState) {
        let Some(d) = self.view.drag.clone() else {
            return;
        };
        let ctx = ui.ctx();
        let ticking = self.view.selection.is_some();
        if ctx.is_being_dragged(d.widget) && s.project(d.id).is_some() && !ticking {
            return;
        }
        self.view.drag = None;
        // egui ends a drag on Escape just as on letting go; only letting go
        // moves the project.
        let let_go = ctx.drag_stopped_id() == Some(d.widget)
            && ui.input(|i| i.pointer.any_released() && !i.key_pressed(Key::Escape));
        let order: Vec<ProjectId> = self.shown(s).iter().map(|p| p.id).collect();
        if let_go && let Some(order) = landed(&order, d.id, d.place) {
            self.ask_order(s, order);
        }
    }

    /// A project's row as drawn, `place` rows down: picked up when a drag
    /// starts on it.
    pub(super) fn drag_row(&mut self, ui: &Ui, id: ProjectId, r: &Response, place: usize) {
        if r.drag_started() {
            let grab = ui
                .input(|i| i.pointer.press_origin())
                .map_or(r.rect.height() / 2.0, |p| p.y - r.rect.top());
            self.view.drag = Some(Drag {
                id,
                widget: r.id,
                row: r.rect,
                grab,
                place,
                started: ui.input(|i| i.time),
            });
        }
    }

    /// Whether `id`'s row is the one being dragged, which the list leaves
    /// out while it follows the pointer.
    pub(super) fn held(&self, id: ProjectId) -> bool {
        self.view.drag.as_ref().is_some_and(|d| d.id == id)
    }

    /// Before the rows of the dragged one's group, with `others` of them
    /// besides it, the first of which is at `first` in the list: where it
    /// would land, from where its copy is.
    pub(super) fn find_place(&mut self, ui: &Ui, first: usize, others: usize) {
        let top = ui.cursor().top();
        let pointer = ui.input(|i| i.pointer.latest_pos());
        if let Some(d) = &mut self.view.drag
            && let Some(p) = pointer
        {
            d.place = first + place_at(p.y - d.grab - top, d.pitch(ui), others);
        }
    }

    /// Before the other row at `place`, or after the last: the gap the
    /// dragged project would land in, opening and closing smoothly.
    pub(super) fn gap(&self, ui: &mut Ui, place: usize) {
        let Some(d) = &self.view.drag else {
            return;
        };
        let open = if d.place == place { d.pitch(ui) } else { 0.0 };
        let id = Id::unique(("project gap", d.started.to_bits(), place));
        let height = ui.ctx().animate_value_with_time(id, open, PART_TIME);
        if height > 0.0 {
            ui.add_space(height);
        }
    }

    /// After the list's rows: the dragged project's copy under the pointer,
    /// and scrolling near the list's ends.
    pub(super) fn drag_over(&self, ui: &mut Ui, s: &UiState) {
        let Some(d) = &self.view.drag else {
            return;
        };
        let Some(p) = s.project(d.id) else {
            return;
        };
        if !ui.ctx().is_being_dragged(d.widget) {
            return;
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) {
            let mark = mark(s, p.id, &Palette::of(ui.ctx()));
            lifted(ui, &p.name, mark.as_ref(), d.row, pointer.y - d.grab);
            scroll_near_edges(ui, pointer.y);
        }
    }
}

/// The place among `others` rows, `pitch` apart, nearest the dragged
/// copy, whose top is `offset` below the first row's.
pub fn place_at(offset: f32, pitch: f32, others: usize) -> usize {
    ((offset / pitch).round().max(0.0) as usize).min(others)
}

/// `order` with `id` moved to `place` among the others, or None if that
/// leaves it where it was.
pub fn landed(order: &[ProjectId], id: ProjectId, place: usize) -> Option<Vec<ProjectId>> {
    let mut out: Vec<ProjectId> = order.iter().copied().filter(|p| *p != id).collect();
    if out.len() == order.len() {
        return None;
    }
    out.insert(place.min(out.len()), id);
    (out != order).then_some(out)
}

/// The dragged row's copy, its top at `top`, kept inside the list and drawn
/// over everything in it.
fn lifted(ui: &Ui, name: &str, mark: Option<&Mark>, row: Rect, top: f32) {
    let pal = Palette::of(ui.ctx());
    let clip = ui.clip_rect();
    let top = top.clamp(clip.top(), (clip.bottom() - row.height()).max(clip.top()));
    let rect = Rect::from_min_size(pos2(row.left(), top), row.size());
    let layer = LayerId::new(Order::Tooltip, Id::unique("dragged project"));
    let painter = ui.ctx().layer_painter(layer);
    let radius = theme::form(ui.ctx()).radius;
    painter.add(ui.visuals().popup_shadow.as_shape(rect, radius));
    let edge = Stroke::new(1.0, pal.border());
    painter.rect(rect, radius, pal.surface, edge, StrokeKind::Inside);
    let pad = ui.spacing().button_padding.x;
    let mut right = rect.right() - pad;
    if let Some(m) = mark {
        let color = m.parts.first().map_or(pal.muted(), |(_, c)| *c);
        let text = WidgetText::from(RichText::new(&m.text).small().color(color));
        let galley = text.into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        right -= galley.size().x;
        let at = pos2(right, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, color);
        right -= ui.spacing().item_spacing.x;
    }
    let text = WidgetText::from(RichText::new(name).color(pal.ink));
    let width = right - rect.left() - pad;
    let galley = text.into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Button);
    let at = pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, pal.ink);
}

/// Scrolls the list while the pointer is near its top or bottom edge and
/// there is more of it that way, faster the nearer the edge.
fn scroll_near_edges(ui: &Ui, y: f32) {
    let (clip, content) = (ui.clip_rect(), ui.min_rect());
    let up = (clip.top() + EDGE - y) / EDGE;
    let down = (y - (clip.bottom() - EDGE)) / EDGE;
    let push = if up > 0.0 && content.top() < clip.top() - 0.5 {
        up.min(1.0)
    } else if down > 0.0 && content.bottom() > clip.bottom() + 0.5 {
        -down.min(1.0)
    } else {
        return;
    };
    let step = push * SCROLL_SPEED * ui.input(|i| i.stable_dt).min(0.1);
    ui.scroll_with_delta_animation(Vec2::new(0.0, step), ScrollAnimation::none());
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_lands_in_the_nearest_place() {
        // Rows 30 points tall with 4 between, as the list draws them.
        let pitch = 34.0;
        assert_eq!(place_at(-40.0, pitch, 3), 0);
        assert_eq!(place_at(16.0, pitch, 3), 0);
        assert_eq!(place_at(18.0, pitch, 3), 1);
        assert_eq!(place_at(2.0 * pitch, pitch, 3), 2);
        assert_eq!(place_at(500.0, pitch, 3), 3);
    }

    #[test]
    fn a_moved_project_lands_at_its_place_among_the_others() {
        let ids: Vec<ProjectId> = (1..=4).map(uuid::Uuid::from_u128).collect();
        let order = |n: &[usize]| n.iter().map(|&i| ids[i - 1]).collect::<Vec<_>>();
        assert_eq!(landed(&ids, ids[3], 0), Some(order(&[4, 1, 2, 3])));
        assert_eq!(landed(&ids, ids[0], 3), Some(order(&[2, 3, 4, 1])));
        assert_eq!(landed(&ids, ids[0], 1), Some(order(&[2, 1, 3, 4])));
        assert_eq!(landed(&ids, ids[2], 1), Some(order(&[1, 3, 2, 4])));
        // Back where it was, or no longer listed.
        assert_eq!(landed(&ids, ids[1], 1), None);
        assert_eq!(landed(&ids, uuid::Uuid::from_u128(9), 0), None);
    }
}
