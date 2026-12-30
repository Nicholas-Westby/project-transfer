//! A picture made into a file that is small enough to send. It keeps every
//! pixel as it is, since the computer that gets it may hold it against its
//! own.

use super::Picture;
use super::shrink::{smaller, within};
use egui::ColorImage;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use std::borrow::Cow;

/// How long the longest side is at most, in pixels.
const LONGEST: usize = 1_280;
/// How often it is made smaller to fit. Each time it is by what it was too
/// large, so the second one mostly does.
const TRIES: usize = 8;

/// `picture` as a PNG of at most `most` bytes, as large as that allows.
pub fn png_within(picture: &Picture, most: usize) -> Option<Vec<u8>> {
    let all = picture.pixels.largest();
    let mut size = within(all.resolution(), LONGEST);
    for _ in 0..TRIES {
        let image = match size == all.resolution() {
            true => Cow::Borrowed(&**all),
            false => Cow::Owned(smaller(all, size)),
        };
        let bytes = png(&image, picture.see_through)?;
        if bytes.len() <= most {
            return Some(bytes);
        }
        // Its bytes go by its area, or nearly.
        let less = 0.95 * (most as f64 / bytes.len() as f64).sqrt();
        size = size.map(|side| ((side as f64 * less) as usize).max(1));
    }
    None
}

fn png(image: &ColorImage, see_through: bool) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut bytes, CompressionType::Default, FilterType::Adaptive);
    let [wide, high] = image.resolution().map(|side| side as u32);
    let pixels = image.pixels().iter();
    let written = match see_through {
        true => {
            let pixels: Vec<u8> = pixels.flat_map(|p| p.to_srgba_unmultiplied()).collect();
            encoder.write_image(&pixels, wide, high, ExtendedColorType::Rgba8)
        }
        false => {
            let pixels: Vec<u8> = pixels.flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            encoder.write_image(&pixels, wide, high, ExtendedColorType::Rgb8)
        }
    };
    written.ok().map(|()| bytes)
}

#[cfg(test)]
#[path = "sent_tests.rs"]
mod tests;
