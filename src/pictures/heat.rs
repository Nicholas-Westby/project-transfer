//! The picture that shows where two others differ: one of them, dimmed and
//! without its colours, and over it how much each part of it differs.

use super::Copies;
use super::shrink::smaller;
use egui::{Color32, ColorImage};

/// How many pixels it has at most: enough for a screen's worth, or for a
/// long page, to be as sharp as the pictures are.
const LARGEST: usize = 3_072 * 3_072;

/// From the least difference that shows to the most there can be. Each is
/// lighter than the one before, so that the order doesn't hang on telling
/// the colours apart, and all are lighter than the dimmed picture.
const RAMP: [[f32; 3]; 4] = [
    [196.0, 60.0, 130.0],
    [240.0, 96.0, 93.0],
    [254.0, 168.0, 100.0],
    [252.0, 253.0, 191.0],
];

/// The colour of a difference: 0 is the least that shows, 1 the most.
pub fn color(much: f32) -> Color32 {
    let [r, g, b] = ramp(much).map(|c| c.round() as u8);
    Color32::from_rgb(r, g, b)
}

fn ramp(much: f32) -> [f32; 3] {
    let at = much.clamp(0.0, 1.0) * (RAMP.len() - 1) as f32;
    let i = (at as usize).min(RAMP.len() - 2);
    let part = at - i as f32;
    std::array::from_fn(|c| RAMP[i][c] + (RAMP[i + 1][c] - RAMP[i][c]) * part)
}

/// How much each part of a picture differs, which may stand for several
/// pixels: the most any of them does, so that a thin line still shows.
#[derive(Clone)]
pub struct Heat {
    /// Pixels to a side of each part.
    each: usize,
    wide: usize,
    /// None where nothing differs.
    all: Vec<Option<f32>>,
}

impl Heat {
    pub fn new(size: [usize; 2]) -> Heat {
        let mut each = 1;
        while size[0].div_ceil(each) * size[1].div_ceil(each) > LARGEST {
            each += 1;
        }
        Heat::of(size, each)
    }

    fn of(size: [usize; 2], each: usize) -> Heat {
        let [wide, high] = size.map(|side| side.div_ceil(each));
        Heat {
            each,
            wide,
            all: vec![None; wide * high],
        }
    }

    /// The pixel at `x` and `y` differs `much`, from 0 to 1.
    pub fn mark(&mut self, x: usize, y: usize, much: f32) {
        let part = &mut self.all[y / self.each * self.wide + x / self.each];
        *part = Some(part.unwrap_or(0.0).max(much));
    }

    fn size(&self) -> [usize; 2] {
        [self.wide, self.all.len() / self.wide]
    }

    /// The same with half as many parts each way.
    fn halved(&self) -> Heat {
        let [wide, high] = self.size();
        let mut half = Heat {
            each: self.each * 2,
            wide: wide.div_ceil(2),
            all: vec![None; wide.div_ceil(2) * high.div_ceil(2)],
        };
        for (i, much) in self.all.iter().enumerate() {
            if let Some(much) = much {
                let to = &mut half.all[i / wide / 2 * half.wide + i % wide / 2];
                *to = Some(to.unwrap_or(0.0).max(*much));
            }
        }
        half
    }

    /// The picture, over the two that were compared: `first`, and `second`
    /// where that one ends.
    pub fn over(mut self, first: &ColorImage, second: &ColorImage) -> Copies {
        let each = self.each;
        let less = |of: &ColorImage, by: usize| {
            let to = of.resolution().map(|side| side.div_ceil(by));
            smaller(of, to)
        };
        let mut under = [first, second].map(|of| less(of, each));
        Copies::drawn(self.size(), |size| {
            if self.size() != size {
                self = self.halved();
                under = [0, 1].map(|i| less(&under[i], 2));
            }
            self.painted(&under)
        })
    }

    /// Over pictures that have a pixel for each part of it.
    fn painted(&self, under: &[ColorImage; 2]) -> ColorImage {
        let pixels = self.all.iter().enumerate().map(|(i, much)| {
            let (x, y) = (i % self.wide, i / self.wide);
            let has = |of: &&ColorImage| x < of.width() && y < of.height();
            let base = under.iter().find(has).map(|of| of[(x, y)]);
            let base = dimmed(base.unwrap_or(Color32::TRANSPARENT));
            let Some(much) = much else {
                return Color32::from_gray(base as u8);
            };
            // Even the faintest covers most of what is under it.
            let over = 0.7 + 0.3 * much;
            let [r, g, b] = ramp(*much).map(|c| (base + (c - base) * over).round() as u8);
            Color32::from_rgb(r, g, b)
        });
        ColorImage::new(self.size(), pixels.collect())
    }
}

/// How light a pixel is, so far down that every colour of the ramp stands
/// out from it, and with enough between dark and light to see what it is of.
fn dimmed(p: Color32) -> f32 {
    let [r, g, b, a] = p.to_array().map(f32::from);
    // What is behind it is a middle grey.
    let light = 0.299 * r + 0.587 * g + 0.114 * b + (255.0 - a) * 0.4;
    18.0 + light * 0.32
}

#[cfg(test)]
#[path = "heat_tests.rs"]
mod tests;
