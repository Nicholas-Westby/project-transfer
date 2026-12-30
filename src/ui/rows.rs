//! Rows of words, and rows with something against their right edge. A row
//! laid out from the right makes its last control first, and Tab and screen
//! readers go through controls in the order they are made. These lay out
//! from the left: where the right-hand part starts follows from how wide it
//! was the pass before, and a pass that finds it changed is drawn again
//! before anyone sees it, as egui's own `Aligned` does. clippy.toml turns
//! away egui's right-to-left layout and its `Sides`, which make the right
//! side first.

use egui::{
    Align, Context, Id, InnerResponse, Layout, NumExt as _, Rect, TextStyle, TextWrapMode, Ui, Vec2,
};
use std::fmt::Debug;
use std::hash::Hash;

mod command;
mod links;
pub use command::{command, note, script, words};
pub use links::Links;

fn row() -> Layout {
    Layout::left_to_right(Align::Center)
}

fn child(ui: &mut Ui, max: Rect) -> Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(max).layout(row()))
}

/// What a row's right-hand part goes by. `salt` tells apart the rows that
/// one sheet or panel shows at once.
fn id(ui: &Ui, salt: impl Hash + Debug) -> Id {
    Id::unique(("row", ui.layer_id(), salt))
}

/// How wide the right-hand part that goes by `salt` came out the pass
/// before, for what is made before it and ends where it starts.
pub fn width(ui: &Ui, salt: impl Hash + Debug) -> Option<f32> {
    known(ui, id(ui, salt)).map(|size| size.x)
}

/// The room the part `id` took the pass before.
fn known(ui: &Ui, id: Id) -> Option<Vec2> {
    ui.data(|d| d.get_temp(id))
}

/// Draws this pass again rather than showing it: something in it was
/// laid out by a size that has changed since.
pub fn again(ctx: &Context, why: &'static str) {
    ctx.request_discard(why);
    if !ctx.will_discard() {
        // Already the last pass a frame gets: the next frame is right.
        ctx.request_repaint();
    }
}

/// Remembers the room the part `id` took, and has the pass that laid it
/// out by another size drawn again. Returns whether it was another.
fn learn(ui: &Ui, id: Id, known: Option<Vec2>, size: Vec2) -> bool {
    if cfg!(debug_assertions) {
        let pass = ui.ctx().cumulative_pass_nr();
        let last: Option<u64> = ui.data(|d| d.get_temp(id.with("pass")));
        ui.data_mut(|d| d.insert_temp(id.with("pass"), pass));
        debug_assert!(last != Some(pass), "two rows drawn at once share a salt");
    }
    if known.is_some_and(|k| (k - size).abs().max_elem() <= 0.01) {
        return false;
    }
    ui.data_mut(|d| d.insert_temp(id, size));
    // A sheet is laid out unseen in the frame it opens, and drawn again.
    if ui.is_visible() {
        again(ui.ctx(), "the right side of a row changed size");
    }
    true
}

/// Lays `add` out left to right inside `rect`, ending at its right edge.
/// Returns what `add` did and the room it took. The first time, when
/// nothing says how wide it is, it is laid out unseen.
pub fn right_in<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    rect: Rect,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, Rect) {
    let id = id(ui, salt);
    let known = known(ui, id);
    let from = (rect.max.x - known.map_or(0.0, |k| k.x)).at_least(rect.min.x);
    let mut part = child(ui, rect.with_min_x(from));
    if known.is_none() {
        part.set_invisible();
    }
    let inner = add(&mut part);
    let used = part.min_rect();
    learn(ui, id, known, used.size());
    (inner, used)
}

/// `add`, left to right, at the right end of what is left of the row `ui`
/// lays out, stopping `margin` short of the edge.
pub fn at_end<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    margin: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let rest = ui.available_rect_before_wrap();
    let (inner, mut used) = right_in(ui, salt, rest.with_max_x(rest.max.x - margin), add);
    used.max.x = rest.max.x;
    ui.advance_cursor_after_rect(used);
    inner
}

/// `add`, left to right, in a row of its own `height` tall, its last
/// control against the right edge.
pub fn at_right<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let size = egui::vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, row(), |ui| at_end(ui, salt, 0.0, add))
}

/// A row of words in several looks, which goes on under itself as one text
/// does: egui makes the first line of a row as high as a button, and the
/// second line of a sentence would stand apart from it.
pub fn text<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.set_row_height(ui.text_style_height(&TextStyle::Body));
        add(ui)
    })
    .inner
}

/// Goes on to the next line of a row that wraps, unless this one still has
/// room for `wide`. egui does that by itself for a widget, but a part of a
/// row gets what is left of the line, however little.
pub fn room_for(ui: &mut Ui, wide: f32) {
    if begun(ui) && ui.layout().main_wrap() && ui.available_size_before_wrap().x < wide {
        next_line(ui);
    }
}

/// Whether the line that is drawn just now has something on it.
fn begun(ui: &Ui) -> bool {
    ui.cursor().left() > ui.max_rect().left() + 0.5
}

/// Goes on to the next line of a row that wraps, which is as tall as the
/// first one.
pub fn next_line(ui: &mut Ui) {
    ui.end_row();
    // Part of the row before anything is on it: egui puts a part of a line
    // without a height half a gap too high, and a text above the middle of
    // the button after it.
    let tall = ui.spacing().interact_size.y;
    ui.set_row_height(tall);
    let line = Rect::from_min_size(ui.cursor().min, egui::vec2(0.0, tall));
    ui.expand_to_include_rect(line);
}

/// A row with something at each end. What is on the left gives way to
/// what is on the right, as with egui's `Sides`, but is made first.
pub struct Ends {
    id: Id,
    height: Option<f32>,
    spacing: Option<f32>,
    wrap_mode: Option<TextWrapMode>,
    least: Option<f32>,
}

impl Ends {
    pub fn new(ui: &Ui, salt: impl Hash + Debug) -> Ends {
        Ends {
            id: id(ui, salt),
            height: None,
            spacing: None,
            wrap_mode: None,
            least: None,
        }
    }

    pub fn height(mut self, height: f32) -> Ends {
        self.height = Some(height);
        self
    }

    /// The least room between the two sides.
    pub fn spacing(mut self, spacing: f32) -> Ends {
        self.spacing = Some(spacing);
        self
    }

    /// Text on the left that is too long is cut short.
    pub fn truncate(mut self) -> Ends {
        self.wrap_mode = Some(TextWrapMode::Truncate);
        self
    }

    /// Text on the left that is too long goes on to more lines.
    pub fn wrap(mut self) -> Ends {
        self.wrap_mode = Some(TextWrapMode::Wrap);
        self
    }

    /// The least room the left side takes: with less beside the right
    /// side, as in a narrow window, the right side goes under it.
    pub fn least(mut self, width: f32) -> Ends {
        self.least = Some(width);
        self
    }

    pub fn show<L, R>(
        self,
        ui: &mut Ui,
        add_left: impl FnOnce(&mut Ui) -> L,
        add_right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let spacing = self.spacing.unwrap_or(ui.spacing().item_spacing.x);
        let mut top = ui.available_rect_before_wrap();
        top.max.y = top.min.y + self.height.unwrap_or(ui.spacing().interact_size.y);
        if ui.is_sizing_pass() {
            return self.unbound(ui, top, spacing, add_left, add_right);
        }
        let known = known(ui, self.id);
        let right_size = known.unwrap_or(Vec2::ZERO);
        let room = (top.width() - right_size.x - spacing).at_least(0.0);
        let under = known.is_some() && self.least.is_some_and(|w| room < w);
        let room = if under { top.width() } else { room };
        let mut left_max = top.with_max_x(top.min.x + room);
        // A row is as tall as what is on its right, and what is on its
        // left is centred beside that.
        left_max.max.y = left_max.max.y.max(top.min.y + right_size.y);
        let mut left = child(ui, left_max);
        if let Some(mode) = self.wrap_mode {
            left.style_mut().wrap_mode = Some(mode);
            // Even cut short, a widget is never narrower than its ellipsis:
            // keep it from painting over the right side.
            let mut clip = left.clip_rect();
            clip.max.x = clip.max.x.min(left_max.max.x);
            left.set_clip_rect(clip);
        }
        if known.is_none() {
            left.set_invisible();
        }
        let l = add_left(&mut left);
        let mut right_at = top.with_min_x(top.max.x - right_size.x);
        if under {
            let y = left.min_rect().bottom() + ui.spacing().item_spacing.y;
            right_at = right_at.translate(egui::vec2(0.0, y - right_at.min.y));
        }
        let mut right = child(ui, right_at);
        if known.is_none() {
            right.set_invisible();
        }
        let r = add_right(&mut right);
        let right_rect = right.min_rect();
        let mut all = left.min_rect() | right_rect;
        if learn(ui, self.id, known, right_rect.size()) {
            // Laid out past the edge to be measured, or as it grew. It takes
            // no room there: a sheet would be that much wider, and stand
            // off its middle for a frame.
            all.max.x = all.max.x.min(top.max.x);
        }
        ui.advance_cursor_after_rect(all);
        (l, r)
    }

    /// In the unseen frame that learns how large a sheet wants to be, each
    /// side takes the room it likes, as egui's `Sides` has it.
    fn unbound<L, R>(
        self,
        ui: &mut Ui,
        top: Rect,
        spacing: f32,
        add_left: impl FnOnce(&mut Ui) -> L,
        add_right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let mut left = child(ui, top);
        let l = add_left(&mut left);
        let left_rect = left.min_rect();
        let mut right = child(ui, top.with_min_x(left_rect.max.x));
        let r = add_right(&mut right);
        let right_rect = right.min_rect();
        learn(ui, self.id, known(ui, self.id), right_rect.size());
        let mut all = left_rect | right_rect;
        all.max.x = left_rect.min.x + left_rect.width() + spacing + right_rect.width();
        ui.advance_cursor_after_rect(all);
        (l, r)
    }
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
