//! Where two pictures differ, as a handful of boxes: what lies near other
//! differences is one place with them.

use super::Fit;

/// The most boxes there are. With more of them nobody sees which matter.
const MOST: usize = 8;
/// How many squares the longest side of a picture is divided into, and the
/// least such a square has a side of, in pixels.
const ACROSS: usize = 64;
const LEAST: usize = 8;
/// How much has to differ in a square for it to count, of the most there can
/// be: one pixel of it, or all of it on average. What stays under both is
/// how a JPEG saved again is off round its lines. Where one picture was made
/// smaller to compare, lines are off by twice as much.
const ONE_PIXEL: f32 = 0.375;
const ON_AVERAGE: f32 = 0.1;

/// A box round something that differs, in pixels: from `min` up to `max`,
/// which is outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub min: [usize; 2],
    pub max: [usize; 2],
}

impl Place {
    /// Both, and what is between them.
    fn with(self, other: Place) -> Place {
        let each = |f: fn(usize, usize) -> usize, a: [usize; 2], b: [usize; 2]| {
            [f(a[0], b[0]), f(a[1], b[1])]
        };
        Place {
            min: each(usize::min, self.min, other.min),
            max: each(usize::max, self.max, other.max),
        }
    }

    /// Whether `other` is `gap` pixels away at most.
    fn near(self, other: Place, gap: usize) -> bool {
        let axis =
            |i: usize| self.min[i] <= other.max[i] + gap && other.min[i] <= self.max[i] + gap;
        axis(0) && axis(1)
    }
}

/// The squares a picture is divided into, and what of each differs.
pub struct Squares {
    size: [usize; 2],
    side: usize,
    wide: usize,
    all: Vec<Option<Square>>,
}

/// What differs in one square: how much its pixels do together, how much the
/// one that does most, and the box round them.
#[derive(Clone, Copy)]
struct Square {
    sum: f32,
    most: f32,
    place: Place,
}

impl Squares {
    pub fn new(size: [usize; 2]) -> Squares {
        let side = (size[0].max(size[1]) / ACROSS).max(LEAST);
        let wide = size[0].div_ceil(side);
        Squares {
            size,
            side,
            wide,
            all: vec![None; wide * size[1].div_ceil(side)],
        }
    }

    /// The pixel at `x` and `y` differs, `much` of the most it could.
    pub fn mark(&mut self, x: usize, y: usize, much: f32) {
        let square = &mut self.all[y / self.side * self.wide + x / self.side];
        let pixel = Place {
            min: [x, y],
            max: [x + 1, y + 1],
        };
        *square = Some(match *square {
            Some(s) => Square {
                sum: s.sum + much,
                most: s.most.max(much),
                place: s.place.with(pixel),
            },
            None => Square {
                sum: much,
                most: much,
                place: pixel,
            },
        });
    }

    /// How many pixels square `i` has: the last ones of a row and of a
    /// column can be cut off.
    fn pixels(&self, i: usize) -> usize {
        let at = [i % self.wide, i / self.wide];
        let side = |way: usize| self.side.min(self.size[way] - at[way] * self.side);
        side(0) * side(1)
    }

    /// The boxes round what was marked in two pictures that `fit` so, from
    /// the top down.
    pub fn places(self, fit: Fit) -> Vec<Place> {
        let times = if fit == Fit::Scaled { 2.0 } else { 1.0 };
        let each = self.all.iter().enumerate();
        let found = each.filter_map(|(i, square)| {
            let s = (*square)?;
            let mean = s.sum / self.pixels(i) as f32;
            let counts = s.most >= times * ONE_PIXEL || mean >= times * ON_AVERAGE;
            counts.then_some(s.place)
        });
        let mut places: Vec<Place> = found.collect();
        let mut gap = self.side / 2;
        loop {
            places = joined(places, gap);
            if places.len() <= MOST {
                break;
            }
            gap *= 2;
        }
        places.sort_by_key(|p| (p.min[1], p.min[0]));
        places
    }
}

/// `places` with those that are `gap` pixels apart or less made one, until
/// no two are.
fn joined(places: Vec<Place>, gap: usize) -> Vec<Place> {
    let mut all: Vec<Place> = Vec::new();
    for mut place in places {
        // One that grew may reach another it didn't before.
        while let Some(i) = all.iter().position(|p| p.near(place, gap)) {
            place = place.with(all.swap_remove(i));
        }
        all.push(place);
    }
    all
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
