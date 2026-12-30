//! The colours of a picture whose file says that its numbers stand for
//! others than a screen's (sRGB), as photos from newer phones and
//! screenshots from a Mac do. Shown by the numbers alone they are paler
//! than they should be, and beside the same picture saved for the web most
//! of it would differ.

use moxcms::{ColorProfile, DataColorSpace, Layout, Transform8BitExecutor, TransformOptions};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

/// Colours no further than this from a screen's, of 255, are a screen's:
/// what makes profiles for those rounds each in its own way, and two copies
/// of a picture would differ by that alone.
const ROUNDED: u8 = 2;
/// How many steps of each colour tell what a profile does.
const STEPS: usize = 16;

/// Turns a picture's colours into a screen's.
pub(super) struct Colors {
    turn: Arc<Transform8BitExecutor>,
    /// What it makes of a few thousand colours. Two profiles that make the
    /// same of them mean the same, whatever else is in them.
    means: Vec<u8>,
    line: Vec<u8>,
}

impl Colors {
    /// None where `profile`, which came with a picture, changes nothing that
    /// shows or is of no use. The picture shows by its numbers then.
    pub fn of(profile: &[u8]) -> Option<Colors> {
        // It may be made to do harm, as all that is in the file.
        catch_unwind(AssertUnwindSafe(|| Colors::read(profile))).ok()?
    }

    fn read(profile: &[u8]) -> Option<Colors> {
        let theirs = ColorProfile::new_from_slice(profile).ok()?;
        // The decoder has made red, green and blue of any others already.
        if theirs.color_space != DataColorSpace::Rgb {
            return None;
        }
        let screen = ColorProfile::new_srgb();
        let (rgba, how) = (Layout::Rgba, TransformOptions::default());
        let turn = theirs
            .create_transform_8bit(rgba, &screen, rgba, how)
            .ok()?;
        let step = |n: usize| (n % STEPS * 255 / (STEPS - 1)) as u8;
        let tried = (0..STEPS.pow(3)).flat_map(|n| {
            let (green, blue) = (n / STEPS, n / STEPS / STEPS);
            [step(n), step(green), step(blue), 255]
        });
        let tried: Vec<u8> = tried.collect();
        let mut means = vec![0; tried.len()];
        turn.transform(&tried, &mut means).ok()?;
        let mut pairs = tried.iter().zip(&means);
        let changes = pairs.any(|(from, to)| from.abs_diff(*to) > ROUNDED);
        let line = Vec::new();
        changes.then_some(Colors { turn, means, line })
    }

    /// What tells one that turns colours in another way.
    pub fn means(&self) -> &[u8] {
        &self.means
    }

    /// Turns the colours in `line`: red, green, blue and how much of what is
    /// behind it a pixel hides, which stays.
    pub fn show(&mut self, line: &mut [[u8; 4]]) {
        self.line.clear();
        self.line.extend_from_slice(line.as_flattened());
        // As it was, if anything is wrong with it.
        let _ = self.turn.transform(&self.line, line.as_flattened_mut());
    }
}

#[cfg(test)]
#[path = "colors_tests.rs"]
mod tests;
