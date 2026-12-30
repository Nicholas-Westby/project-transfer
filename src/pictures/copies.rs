//! A picture's pixels with smaller copies of them. A graphics card drawing
//! a large picture small skips most of its pixels, so what draws takes a
//! copy that is less than twice the size it needs.

use super::shrink::smaller;
use egui::ColorImage;
use std::fmt;
use std::sync::Arc;

/// How long the longest side of the smallest copy is, at most.
pub(super) const SMALLEST: usize = 160;

/// The largest first, and each half as large as the one before.
#[derive(Clone)]
pub struct Copies(Vec<Arc<ColorImage>>);

impl Copies {
    /// `image` and the smaller copies of it.
    pub fn of(image: ColorImage) -> Copies {
        let mut all = vec![Arc::new(image)];
        while let Some(half) = halved(all[all.len() - 1].resolution()) {
            let next = smaller(&all[all.len() - 1], half);
            all.push(Arc::new(next));
        }
        Copies(all)
    }

    /// As many copies as `of` keeps of a picture of `size`, each drawn at
    /// the size that `draw` is given.
    pub(super) fn drawn(size: [usize; 2], draw: impl FnMut([usize; 2]) -> ColorImage) -> Copies {
        let sizes = std::iter::successors(Some(size), |size| halved(*size));
        Copies(sizes.map(draw).map(Arc::new).collect())
    }

    pub fn largest(&self) -> &Arc<ColorImage> {
        &self.0[0]
    }

    /// The copy to draw with its longer side `long` pixels long: the
    /// smallest that has as many there, or the largest that has no more than
    /// `most`. By the shorter side a line of pixels would be drawn from its
    /// smallest copy, however long it shows.
    pub fn for_side(&self, long: f32, most: usize) -> &Arc<ColorImage> {
        let side = |c: &Arc<ColorImage>| c.width().max(c.height());
        let fits = |c: &&Arc<ColorImage>| side(c) <= most;
        let enough = |c: &&Arc<ColorImage>| side(c) as f32 >= long;
        let mut fitting = self.0.iter().filter(fits);
        let first = fitting.next();
        let last = fitting.take_while(enough).last();
        last.or(first).unwrap_or(&self.0[self.0.len() - 1])
    }

    /// Memory they take.
    pub fn bytes(&self) -> usize {
        self.0.iter().map(|c| c.as_raw().len()).sum()
    }
}

/// The size of the copy after one of `size`, if there is any.
fn halved(size: [usize; 2]) -> Option<[usize; 2]> {
    (size[0].max(size[1]) > SMALLEST).then(|| size.map(|side| side.div_ceil(2)))
}

/// They are a file's content, which has no place in a log.
impl fmt::Debug for Copies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [wide, high] = self.largest().resolution();
        write!(f, "{wide} × {high} pixels")
    }
}

impl PartialEq for Copies {
    fn eq(&self, other: &Copies) -> bool {
        self.largest() == other.largest()
    }
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
