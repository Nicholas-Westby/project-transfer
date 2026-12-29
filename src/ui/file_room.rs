//! How two copies and their scroll bars share the room there is for them,
//! and how their lines are laid out in it.

use super::file_layout::{Key, Layout};
use super::file_line::{Gutter, PAD, ROW, font, glyph_width};
use super::file_pair::Two;
use super::file_strip;
use super::file_wrap::Pen;
use super::scroll_pair::half;
use egui::{Color32, Id, Ui};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Long lines go on after this many characters at the soonest: in less room
/// than that, they are easier to read scrolled sideways a little.
const LEAST: f32 = 12.0;

/// How many different signs of a text are drawn to see how wide they are. A
/// thousand of them take about as long as a frame, and few texts have more.
const DRAWN: usize = 4_000;

/// It is worked out before the copies are drawn, so that what goes over
/// them lines up with them, and nothing moves once a bar turns out to be
/// needed.
#[derive(Clone, Copy, PartialEq)]
pub struct Room {
    /// How tall all of it is.
    pub tall: f32,
    /// How wide the longest row of the two is, its number included, how
    /// wide a number is and how wide a copy shows.
    pub wide: f32,
    number: f32,
    copy: f32,
    /// How tall all the rows are.
    lines: f32,
    /// How much a bar takes, with the gap before it, and the strip that
    /// shows where the copies differ.
    bar: f32,
    pub strip: f32,
    /// Whether the rows scroll sideways, and up and down.
    pub across: bool,
    pub down: bool,
}

impl Room {
    /// The room for `two` in what is left of `ui`'s width and `tall`
    /// points of height, and how their lines are laid out in it, less what
    /// is folded and not `open`.
    pub fn new(ui: &Ui, two: &Two<'_>, tall: f32, open: &BTreeSet<Key>) -> (Room, Arc<Layout>) {
        let mut room = Room {
            tall,
            wide: 0.0,
            number: Gutter::for_both(ui, two.lines.texts).width,
            copy: 0.0,
            lines: 0.0,
            bar: ui.spacing().scroll.allocated_width(),
            strip: match two.lines.differences.is_empty() {
                true => 0.0,
                false => file_strip::BESIDE,
            },
            across: false,
            down: false,
        };
        // Either bar takes room that can make the other one needed. Neither
        // is ever taken away again, or the two could go back and forth.
        loop {
            let copy = half(ui.available_width() - room.beside());
            let layout = match two.wrap {
                true => {
                    let text = text_width(ui, copy - room.number);
                    room.wide = room.number + text + PAD;
                    written(ui, two.opened, "two", text, open, |pen| {
                        Layout::wrapped(&two.lines, pen, open)
                    })
                }
                false => {
                    let layout = written(ui, two.opened, "two whole", 0.0, open, |pen| {
                        Layout::whole(&two.lines, pen)
                    });
                    room.wide = room.number + layout.wide + 2.0 * PAD;
                    layout
                }
            };
            room.copy = copy;
            room.lines = layout.pieces.len() as f32 * ROW;
            let across = room.across || room.wide > copy + 0.5;
            let view = tall - if across { room.bar } else { 0.0 };
            let down = room.down || room.lines > view;
            if (across, down) == (room.across, room.down) {
                return (room, layout);
            }
            (room.across, room.down) = (across, down);
        }
    }

    /// What is taken at the right of the two copies.
    pub fn beside(&self) -> f32 {
        match self.down {
            true => self.bar + self.strip,
            false => 0.0,
        }
    }

    /// How tall the part of the rows is that shows.
    pub fn view(&self) -> f32 {
        self.tall - if self.across { self.bar } else { 0.0 }
    }

    /// How far down the rows scroll.
    pub fn end(&self) -> f32 {
        (self.lines - self.view()).max(0.0)
    }

    /// How much of a row shows beside its number.
    pub fn text(&self) -> f32 {
        (self.copy - self.number).max(0.0)
    }

    /// How far sideways the rows scroll.
    pub fn side(&self) -> f32 {
        (self.wide - self.copy).max(0.0)
    }
}

/// How wide the text of a row is where there are `room` points beside its
/// number.
pub(super) fn text_width(ui: &Ui, room: f32) -> f32 {
    (room - PAD).max(LEAST * glyph_width(ui, '0'))
}

/// What `write` makes with a pen for rows `wide` points wide, where the
/// stretches that are `open` show. `of` tells the lines of one copy from those
/// of two: the first to be read shows alone, as wide as it is beside the other
/// one a moment later.
pub(super) fn written(
    ui: &Ui,
    opened: u64,
    of: &str,
    wide: f32,
    open: &BTreeSet<Key>,
    write: impl FnOnce(&mut Pen<'_>) -> Layout,
) -> Arc<Layout> {
    let plain = glyph_width(ui, '0');
    let key = (of, wide.to_bits(), plain.to_bits(), open);
    kept(ui, opened, key, || {
        let font = font();
        // Asked for each one, the fonts would take half a second for a long
        // text in Japanese.
        let (mut known, mut drawn) = (HashMap::new(), 0);
        ui.ctx().fonts_mut(|f| {
            let mut sign = |sign: &str| {
                if let Some(wide) = known.get(sign) {
                    return *wide;
                }
                let mut of = |c| f.glyph_width(&font, c);
                let mut chars = sign.chars();
                let wide = match (chars.next().map(&mut of), chars.next()) {
                    (Some(wide), None) if wide > 0.0 => wide,
                    // Several are drawn as one or beside each other, and what
                    // has no width of its own as a box or a blank.
                    _ if drawn < DRAWN => {
                        drawn += 1;
                        let ink = Color32::PLACEHOLDER;
                        let shown = f.layout_no_wrap(sign.into(), font.clone(), ink);
                        shown.size().x
                    }
                    // Rather too wide than cut off.
                    _ => {
                        let each = sign.chars().map(|c| match f.has_glyph(&font, c) {
                            true => f.glyph_width(&font, c),
                            false => 2.0 * plain,
                        });
                        each.sum()
                    }
                };
                known.insert(sign.to_owned(), wide);
                wide
            };
            write(&mut Pen {
                wide,
                plain,
                sign: &mut sign,
            })
        })
    })
}

/// The layouts of one opening of the viewer, by what each goes by.
#[derive(Clone, Default)]
struct Kept {
    opened: u64,
    all: Vec<(u64, Arc<Layout>)>,
}

/// The layout made for `key` in the opening `opened`, or the one that `make`
/// makes: a long file takes too long to lay out in every frame.
pub(super) fn kept(
    ui: &Ui,
    opened: u64,
    key: impl std::hash::Hash,
    make: impl FnOnce() -> Layout,
) -> Arc<Layout> {
    let key = egui::util::hash(key);
    let id = Id::unique("how the lines of the copies are laid out");
    let kept: Kept = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut all = match kept.opened == opened {
        true => kept.all,
        false => Vec::new(),
    };
    if let Some((_, layout)) = all.iter().find(|(k, _)| *k == key) {
        return layout.clone();
    }
    let layout = Arc::new(make());
    // Beside a bar and without one are two.
    all.insert(0, (key, layout.clone()));
    all.truncate(3);
    ui.data_mut(|d| d.insert_temp(id, Kept { opened, all }));
    layout
}

#[cfg(test)]
#[path = "file_room_tests.rs"]
mod tests;
