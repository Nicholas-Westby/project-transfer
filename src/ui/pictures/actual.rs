//! Pictures at their own size, a point for each pixel, seen through a window
//! as large as there is room for. Bars, keys or a drag move it, and over two
//! pictures side by side it moves as one. A picture of which there is only a
//! smaller copy to draw is as large as that, and the viewer says how large
//! that is: made larger, it would only be a blur.

use super::{LEAST, MARGIN};
use crate::ui::scroll::{self, LINE};
use crate::ui::scroll_pair::{self, Pair};
use egui::emath::GuiRounding as _;
use egui::scroll_area::{DragScroll, ScrollSource};
use egui::{CursorIcon, Id, Pos2, Rect, ScrollArea, Ui, UiBuilder, Vec2, vec2};

/// Whether pictures that are larger than their room show at their own size
/// in the viewer. It stays for as long as the app runs.
pub fn on(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp(key())).unwrap_or_default()
}

/// Whether pictures of the size `own` do in `room`. All of those that fit
/// shows anyway, and an icon larger than it is.
pub(super) fn counts(ui: &Ui, own: Vec2, room: Vec2) -> bool {
    let need = own + Vec2::splat(2.0 * MARGIN);
    on(ui) && (need.x > room.x || need.y > room.y)
}

pub fn turn(ui: &Ui, on: bool) {
    ui.data_mut(|d| d.insert_temp(key(), on));
}

/// Has the window open anew over what it opens over.
pub(super) fn forget(ui: &Ui) {
    ui.data_mut(|d| d.remove::<Place>(place()));
}

fn key() -> Id {
    Id::unique("pictures at their own size")
}

/// How tall a window over pictures of the size `own` is in `room`.
pub(super) fn tall(ui: &Ui, own: Vec2, room: Vec2) -> f32 {
    let need = own + Vec2::splat(2.0 * MARGIN);
    let bar = match need.x > room.x {
        true => ui.spacing().scroll.allocated_width(),
        false => 0.0,
    };
    (need.y + bar).max(LEAST).min(room.y)
}

/// What is seen through a window.
pub(super) struct Seen {
    /// The opening of the viewer it is in. Each starts anew.
    pub opened: u64,
    /// How large the pictures are, both together if there are two.
    pub own: Vec2,
    /// What the window opens over, from their top left.
    pub first: Vec2,
    /// A drag moves the window, and nothing in it.
    pub drags: bool,
}

/// Where the window is, from the top left of all it moves over.
#[derive(Clone, Copy)]
struct Place {
    opened: u64,
    at: Vec2,
}

/// How a window and what it moves over are laid out.
struct Laid {
    area: ScrollArea,
    /// Where it is.
    at: Vec2,
    /// All it moves over.
    all: Vec2,
    /// The same in rows, as text has: how high one is, and how many.
    rows: (f32, usize),
}

impl Seen {
    /// Lays out a window as large as `room`, of which it shows `part` of the
    /// width beside each other.
    fn laid(&self, ui: &Ui, room: Vec2, part: fn(f32) -> f32) -> Laid {
        let need = self.own + Vec2::splat(2.0 * MARGIN);
        let bar = ui.spacing().scroll.allocated_width();
        let mut window = room;
        // Either bar takes room from the other way, which can then need one.
        let across = |window: Vec2| need.x > part(window.x);
        let wide = across(window);
        if wide {
            window.y -= bar;
        }
        if need.y > window.y {
            window.x -= bar;
            if !wide && across(window) {
                window.y -= bar;
            }
        }
        window.x = part(window.x);
        let all = need.max(window);
        let at = match self.last(ui) {
            Some(last) => last.at,
            None => self.first + Vec2::splat(MARGIN) - window / 2.0,
        };
        let at = at.clamp(Vec2::ZERO, all - window);
        let count = (all.y / LINE).ceil().max(1.0);
        let area = ScrollArea::both()
            .auto_shrink([false; 2])
            .max_height(room.y)
            .scroll_offset(at);
        let drag = ScrollSource {
            drag: DragScroll::Always,
            ..ScrollSource::default()
        };
        let area = match self.drags && all != window {
            true => area
                .scroll_source(drag)
                .on_hover_cursor(CursorIcon::Grab)
                .on_drag_cursor(CursorIcon::Grabbing),
            false => area,
        };
        Laid {
            area,
            at,
            all,
            rows: (all.y / count, count as usize),
        }
    }

    fn last(&self, ui: &Ui) -> Option<Place> {
        let last: Option<Place> = ui.data(|d| d.get_temp(place()));
        last.filter(|p| p.opened == self.opened)
    }

    /// Where the pictures are, in the middle of all that starts at `min`.
    fn placed(&self, ui: &Ui, min: Pos2, all: Vec2) -> Rect {
        let at = min + (all - self.own) / 2.0;
        Rect::from_min_size(at.round_to_pixels(ui.pixels_per_point()), self.own)
    }

    /// Keeps where the window is `now`, if its user moved it from `at`. One
    /// that only has less to move over, as another way or a larger window
    /// can have it, goes back to where it was.
    fn keep(&self, ui: &Ui, at: Vec2, now: Vec2) {
        if (now - at).length() > 0.5 {
            let opened = self.opened;
            ui.data_mut(|d| d.insert_temp(place(), Place { opened, at: now }));
        }
    }
}

fn place() -> Id {
    Id::unique("where pictures at their own size are scrolled to")
}

/// What a window at `room` is drawn in. It shows pictures as they are to
/// its edges, where text gets fainter while there is more of it.
fn window(ui: &mut Ui, room: Rect) -> Ui {
    let mut ui = ui.new_child(UiBuilder::new().max_rect(room));
    ui.spacing_mut().scroll.fade.strength = 0.0;
    ui
}

/// A window at `room`, called `name`, over what `add` draws where it is told.
pub(super) fn one(
    ui: &mut Ui,
    seen: &Seen,
    name: &str,
    room: Rect,
    add: impl FnOnce(&mut Ui, Rect),
) {
    super::well(ui, room);
    let laid = seen.laid(ui, room.size(), |wide| wide);
    let mut ui = window(ui, room);
    // Its rows are parts of one picture.
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let salt = ("one window", seen.opened);
    let out = scroll::text_rows(&mut ui, salt, name, laid.area, laid.rows, |ui, rows| {
        ui.set_min_width(laid.all.x);
        let up = vec2(0.0, rows.start as f32 * laid.rows.0);
        add(ui, seen.placed(ui, ui.max_rect().min - up, laid.all));
    });
    seen.keep(&ui, laid.at, out.state.clamped_offset());
}

/// Two windows in `room`, called by `names`, that move as one. `add` draws
/// what is in either.
pub(super) fn both(
    ui: &mut Ui,
    seen: &Seen,
    names: [&str; 2],
    room: Rect,
    mut add: impl FnMut(&mut Ui, usize, Rect),
) {
    let laid = seen.laid(ui, room.size(), scroll_pair::half);
    let mut ui = window(ui, room);
    let pair = Pair {
        names,
        rows: laid.rows,
        wide: laid.all.x,
    };
    let salt = ("two windows", seen.opened);
    let shown = scroll_pair::show(&mut ui, salt, pair, laid.area, |ui, i, rows| {
        super::well(ui, ui.clip_rect());
        let up = vec2(0.0, rows.start as f32 * laid.rows.0);
        add(ui, i, seen.placed(ui, ui.max_rect().min - up, laid.all));
    });
    seen.keep(&ui, laid.at, shown.offset);
}
