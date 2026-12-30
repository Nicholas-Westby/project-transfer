//! How two pictures lie over each other, and the room they take.

use super::two::Two;
use super::{LEAST, actual, own};
use crate::ui::scroll_pair;
use egui::{Rect, Sense, Ui, Vec2, vec2};

/// How large two pictures are together, in points where one has a pixel, and
/// which part of that each of them covers.
pub(super) struct Laid {
    pub own: Vec2,
    covers: [Vec2; 2],
}

impl Laid {
    pub fn of(two: &Two<'_>) -> Laid {
        let sides = two.pictures.map(own);
        let Some(found) = two.compared else {
            let own = sides[0].max(sides[1]);
            return Laid {
                own,
                covers: sides.map(|side| side / own),
            };
        };
        let size = |[wide, high]: [usize; 2]| vec2(wide as f32, high as f32);
        let covers = found.covers.map(size);
        // They were compared as large as the smaller of them, or as what is
        // kept of a large one. They show as large as the larger.
        let larger = |i: usize| sides[i] / covers[i];
        let larger = larger(0).max(larger(1)).max(Vec2::splat(1.0));
        let all = size(found.size);
        Laid {
            own: all * larger,
            covers: covers.map(|part| part / all),
        }
    }

    /// The same where they are `own` large.
    pub fn at(self, own: Vec2) -> Laid {
        Laid { own, ..self }
    }

    /// The middle of the place number `n` where `two` differ, from the top
    /// left.
    pub fn middle(&self, two: &Two<'_>, n: usize) -> Option<Vec2> {
        let found = two.compared?;
        let place = found.places.get(n)?;
        let part =
            |i: usize| (place.min[i] + place.max[i]) as f32 / 2.0 / found.size[i].max(1) as f32;
        Some(self.own * vec2(part(0), part(1)))
    }

    /// Where the picture `i` is, where the two together are in `all`.
    pub fn part(&self, all: Rect, i: usize) -> Rect {
        Rect::from_min_size(all.min, all.size() * self.covers[i])
    }
}

/// Takes the room for two pictures that are `own` large together, and
/// `there_is` as far as there is of them, over `bottom`. It is as tall
/// whichever way they are held against each other, so that nothing moves as
/// their user goes from one to the next. Returns it, and what there was.
pub(super) fn place(ui: &mut Ui, own: Vec2, there_is: Vec2, bottom: f32) -> (Rect, Vec2) {
    let left = (bottom - ui.cursor().top()).max(LEAST);
    let room = vec2(ui.available_width(), left);
    let half = vec2(scroll_pair::half(room.x), left);
    let tall = match actual::counts(ui, own, half) {
        true => actual::tall(ui, there_is, half),
        false => super::tall(own, room),
    };
    let (well, _) = ui.allocate_exact_size(vec2(room.x, tall), Sense::hover());
    (well, room)
}

/// The left and the right half of `room`, as far apart as two texts are.
pub(super) fn halves(room: Rect) -> [Rect; 2] {
    let half = scroll_pair::half(room.width());
    [
        room.with_max_x(room.left() + half),
        room.with_min_x(room.right() - half),
    ]
}
