//! Two texts side by side that scroll as one, such as two copies of a
//! file: one bar moves both up and down, and one sideways. Each text is a
//! stop of its own for the keyboard, called by its own name, and the keys
//! move both from either.

use super::scroll::{Area, EDGE, after, prompt, stop_at, stop_id};
use super::scroll_bar;
use super::scroll_reveal::{reveal, through};
use egui::{Id, Rect, ScrollArea, Ui, UiBuilder, Vec2, pos2, vec2};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;

/// The room between the two texts.
pub const BETWEEN: f32 = 8.0;

/// Two texts line for line.
#[derive(Clone, Copy)]
pub struct Pair<'a> {
    pub names: [&'a str; 2],
    /// How high a row is, and how many there are.
    pub rows: (f32, usize),
    /// How wide the wider of them is.
    pub wide: f32,
}

/// Two texts, once drawn.
pub struct Shown {
    /// Where they are scrolled to now.
    pub offset: Vec2,
    /// Each as a stop for the keyboard, while there is more than shows.
    pub stops: [Id; 2],
}

/// Shows `pair` in `area`. `add` draws the rows in sight of one of the two,
/// 0 the left one and 1 the right. `salt` tells the area from the others
/// of the `Ui` it is in.
#[allow(clippy::disallowed_methods)] // Where every scrolling area is made.
pub fn show(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    pair: Pair<'_>,
    area: ScrollArea,
    mut add: impl FnMut(&mut Ui, usize, Range<usize>),
) -> Shown {
    let stops = [0, 1].map(|i| stop_id(ui, (&salt, i)));
    let (row, rows) = pair.rows;
    let area = Area::from(prompt(area).id_salt(&salt));
    let mut within = None;
    let drawn = scroll_bar::draw(ui, area, |ui, area, inside| {
        area.show_viewport(ui, |ui, view| {
            inside.enter(ui);
            let half = half(view.width());
            // As far as the wider one needs, so that both move alike.
            ui.set_width(view.width() + (pair.wide - half).max(0.0));
            ui.set_height(row * rows as f32);
            let last = ((view.max.y / row).ceil() as usize).min(rows);
            let first = ((view.min.y / row).floor() as usize).min(last);
            let origin = ui.max_rect().min;
            let clip = ui.clip_rect();
            let shows = [0, 1].map(|i| {
                let left = origin.x + i as f32 * (half + BETWEEN);
                let shows = Rect::from_min_size(
                    pos2(left + view.min.x, origin.y + view.min.y),
                    vec2(half, view.height()),
                );
                let lines = Rect::from_min_size(
                    pos2(left, origin.y + first as f32 * row),
                    vec2(pair.wide.max(half), (last - first) as f32 * row),
                );
                let mut text = ui.new_child(UiBuilder::new().id_salt(i).max_rect(lines));
                // Neither runs into the other.
                text.set_clip_rect(clip.intersect(shows));
                stop_at(&mut text, stops[i], pair.names[i], row, |ui| {
                    // A row keeps its ids wherever the text is scrolled to.
                    ui.skip_ahead_auto_ids(first);
                    add(ui, i, first..last);
                });
                shows
            });
            // A control among the rows can be cut off at the edge.
            let has = ui.memory(|m| m.focused());
            within = reveal(ui, stops.into_iter().find(|s| has == Some(*s)));
            shows
        })
    });
    let out = drawn.out;
    let more = out.content_size - out.inner_rect.size();
    for (stop, shows) in stops.into_iter().zip(out.inner) {
        after(ui, stop, more, shows.expand(EDGE));
    }
    through(ui, within, out.inner_rect);
    Shown {
        offset: out.state.clamped_offset(),
        stops,
    }
}

/// How wide each of two texts is in `width` points.
pub fn half(width: f32) -> f32 {
    ((width - BETWEEN) / 2.0).max(0.0)
}
