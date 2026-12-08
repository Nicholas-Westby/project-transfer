//! The right edge of a resizable project list. The main button drags it,
//! and Escape puts a dragged edge back; Tab reaches it, and then the arrow
//! keys move it; screen readers hear a splitter whose width they can set.
//! A double-click, Enter or a screen reader's click fits the names.

use super::App;
use super::list_width::{self, SMALL, Size};
use super::theme::SHEET_RADIUS;
use crate::core::UiState;
use crate::model::ListWidth;
use egui::accesskit::{Action as A11y, ActionData, Orientation};
use egui::{
    Color32, CursorIcon, Event, EventFilter, Id, Key, PointerButton, Rect, Response, Sense, Stroke,
    Ui, WidgetInfo, WidgetType, pos2,
};

/// How far either side of the edge the pointer takes hold of it.
const REACH: f32 = 4.0;
/// How far an arrow key moves the edge, and with Shift.
const STEP: f32 = 10.0;
const JUMP: f32 = 50.0;
/// The keys that move the edge.
const MOVERS: [Key; 4] = [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End];
const NAME: &str = "Project list width";
/// For screen readers, which don't show the tip.
const KEYS: &str = "The arrow keys change the width. Enter fits the names.";
const TIP: &str = "Drag to change the width of the list. Double-click to fit the names.";
/// The project's card starts this far inside the list's top and bottom, as
/// `project_view` lays it out; the line runs down its straight side.
const CARD_INSET: f32 = 16.0;

fn id() -> Id {
    Id::new("project list edge")
}

/// A drag of the edge under way.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    /// The width when it was taken hold of, which Escape goes back to.
    start: f32,
    /// How far right of the edge the pointer took hold of it, so the edge
    /// doesn't jump to the pointer.
    grab: f32,
    now: f32,
}

/// The edge's line, drawn once the project beside the list is, while the
/// edge is hovered, dragged or has the keyboard.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    x: f32,
    top: f32,
    bottom: f32,
    color: Option<Color32>,
}

impl App {
    /// The list's width once what was asked of its edge this frame is
    /// done: a drag, a double-click, a key or a screen reader's request.
    /// Read before the list is drawn, from the edge as it was last frame.
    pub(super) fn edge_input(&mut self, ui: &Ui, s: &UiState, size: Size) -> f32 {
        let ctx = ui.ctx();
        let r = ctx.read_response(id());
        // Under a sheet, nothing reaches the edge, and a move not saved yet
        // goes back.
        let Some(r) = r.filter(|r| ctx.memory(|m| m.allows_interaction(r.layer_id))) else {
            self.view.edge_drag = None;
            self.view.edge_held = None;
            return size.width;
        };
        if let Some(width) = self.edge_drag(ui, &r, size) {
            return width;
        }
        let keep = |w: f32| list_width::kept(w, size.widest);
        let shown = self.view.edge_held.map_or(size.width, keep);
        let (moved, enter) = match r.has_focus() {
            true => keyed(ui, shown, size.widest),
            false => (None, false),
        };
        if moved.is_some() {
            self.view.edge_held = moved;
        }
        // Saved once the keys are let go, as a drag is: a key held down
        // repeats many times a second.
        let down = ui.input(|i| MOVERS.iter().any(|k| i.key_down(*k)));
        let mut want = if down { None } else { self.view.edge_held };
        let clicked = ui.input(|i| i.num_accesskit_action_requests(id(), A11y::Click) > 0);
        if enter || clicked || r.double_clicked() {
            want = Some(list_width::fit(ui, s));
        }
        if let Some(asked) = screen_reader(ui, want.unwrap_or(shown)) {
            want = Some(asked);
        }
        let Some(width) = want.map(keep) else {
            return shown;
        };
        self.view.edge_held = None;
        if width != size.width {
            self.ask_width(ListWidth::Resizable(width));
        }
        width
    }

    /// The width a drag with the main button shows, while one is under way
    /// or as it ends.
    fn edge_drag(&mut self, ui: &Ui, r: &Response, size: Size) -> Option<f32> {
        if r.dragged_by(PointerButton::Primary) {
            let (pointer, origin) =
                ui.input(|i| (i.pointer.interact_pos(), i.pointer.press_origin()));
            let d = self.view.edge_drag.get_or_insert_with(|| Drag {
                start: size.width,
                grab: origin.map_or(0.0, |o| o.x - (size.left + size.width)),
                now: size.width,
            });
            if let Some(p) = pointer {
                d.now = list_width::kept(p.x - d.grab - size.left, size.widest);
            }
            return Some(d.now);
        }
        let d = self.view.edge_drag.take()?;
        // Let go, and saved once. Escape ends a drag too (egui stops it), and
        // puts the edge back.
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            return Some(d.start);
        }
        if d.now != d.start {
            self.ask_width(ListWidth::Resizable(d.now));
        }
        Some(d.now)
    }

    /// Adds the edge once the list is drawn, so Tab comes to it after the
    /// list and before the project. `list` is where the list was drawn.
    pub(super) fn list_edge(&mut self, ui: &mut Ui, list: Rect, size: Size) -> Look {
        let x = list.right();
        let strip = Rect::from_x_y_ranges(x - REACH..=x + REACH, list.y_range());
        let r = ui.interact(strip, id(), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo {
            label: Some(NAME.into()),
            value: Some(f64::from(size.width)),
            ..WidgetInfo::new(WidgetType::ResizeHandle)
        });
        ui.ctx().accesskit_node_builder(id(), |node| {
            node.set_min_numeric_value(f64::from(SMALL));
            node.set_max_numeric_value(f64::from(size.widest));
            node.set_numeric_value_step(f64::from(STEP));
            node.set_numeric_value_jump(f64::from(JUMP));
            // A bar standing between the list and the project.
            node.set_orientation(Orientation::Vertical);
            node.set_description(KEYS);
            for action in [A11y::Increment, A11y::Decrement, A11y::SetValue] {
                node.add_action(action);
            }
        });
        if r.has_focus() {
            // The arrows move the edge, not the keyboard to the next control.
            let arrows = EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(id(), arrows));
        }
        let dragging = self.view.edge_drag.is_some();
        if r.hovered() || dragging {
            ui.ctx().set_cursor_icon(cursor(size));
        }
        // At the pointer: the edge runs the list's whole height, and under it
        // the tip would land at the bottom of the window. Not while dragging:
        // egui keeps an open tip open while the pointer is on the edge, and
        // the edge moves with the pointer.
        let r = if dragging {
            r
        } else {
            r.on_hover_text_at_pointer(TIP)
        };
        let widgets = &ui.visuals().widgets;
        let color = if dragging || r.has_focus() {
            Some(widgets.active.bg_stroke.color)
        } else if r.hovered() {
            Some(widgets.hovered.bg_stroke.color)
        } else {
            None
        };
        let inset = CARD_INSET + f32::from(SHEET_RADIUS);
        Look {
            x,
            top: list.top() + inset,
            bottom: list.bottom() - inset,
            color,
        }
    }
}

/// Where the keys pressed this frame, repeats too, take the edge from
/// `from`, and whether Enter asked for the names to fit.
fn keyed(ui: &Ui, from: f32, widest: f32) -> (Option<f32>, bool) {
    ui.input(|i| {
        let (mut to, mut enter) = (None, false);
        for e in &i.events {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = e
            else {
                continue;
            };
            let step = if modifiers.shift { JUMP } else { STEP };
            let at = to.unwrap_or(from);
            let moved = match key {
                Key::ArrowLeft => at - step,
                Key::ArrowRight => at + step,
                Key::Home => SMALL,
                Key::End => widest,
                Key::Enter => {
                    enter = true;
                    continue;
                }
                _ => continue,
            };
            to = Some(list_width::kept(moved, widest));
        }
        (to, enter)
    })
}

/// The width a screen reader asked for this frame, stepping from `from`.
fn screen_reader(ui: &Ui, from: f32) -> Option<f32> {
    ui.input(|i| {
        let more = i.num_accesskit_action_requests(id(), A11y::Increment) as f32;
        let less = i.num_accesskit_action_requests(id(), A11y::Decrement) as f32;
        let mut want = (more + less > 0.0).then_some(from + STEP * (more - less));
        for asked in i.accesskit_action_requests(id(), A11y::SetValue) {
            if let Some(ActionData::NumericValue(v)) = asked.data
                && v.is_finite()
            {
                want = Some(v as f32);
            }
        }
        want
    })
}

/// Which ways the edge can go, as the pointer shows it.
fn cursor(size: Size) -> CursorIcon {
    match (size.width <= SMALL, size.width >= size.widest) {
        (true, true) => CursorIcon::NotAllowed,
        (true, false) => CursorIcon::ResizeEast,
        (false, true) => CursorIcon::ResizeWest,
        (false, false) => CursorIcon::ResizeHorizontal,
    }
}

/// Draws the edge's line over the project beside the list, which is drawn
/// after the edge is added.
pub fn paint(ui: &Ui, look: Option<Look>) {
    if let Some(Look {
        x,
        top,
        bottom,
        color: Some(color),
    }) = look
    {
        let line = [pos2(x, top), pos2(x, bottom)];
        ui.painter().line_segment(line, Stroke::new(2.0, color));
    }
}
